use std::collections::BTreeMap;
use std::fmt::{Debug, Write};
use chrono::{DateTime, Duration, Local, Utc};
use std::string::String;
use colored::Colorize;
use log::{debug, error, trace};
use systemd::Journal;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum Errors {
    #[error("reached the end of the systemd journal")]
    JournalEOF,

    #[error("journal event did not have any BootID - unexpected")]
    NoBootID,

    #[error("unexpected io error")]
    IoError(#[from] std::io::Error),

    #[error("unexpected utf8 parsing error")]
    Utf8Error(#[from] std::str::Utf8Error),

    #[error("format error")]
    FormatError(#[from] std::fmt::Error),
}

#[derive(
    Ord, PartialOrd, Eq, PartialEq, Clone
)]
pub struct BootEntry {
    pub boot_id: String,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
}

// Print BootEntry!
impl Debug for BootEntry {
    fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
        let output = format!("{{ boot_id: {}, start_time: {}, end_time: {} }}",
                             self.boot_id,
                             self.start_time.with_timezone(&Local),
                             self.end_time.with_timezone(&Local));

        f.write_str(output.as_str())
    }
}

pub type BootSessionFilter = Box<dyn Fn(&BootEntry, &BTreeMap<String, BootEntry>) -> bool>;


pub fn collect_up_to_n_sessions(n: usize) -> BootSessionFilter {
    Box::new(move |_, tracker| {
        let len = tracker.len();
        trace!("Checking if {} < {}", len, n);

        tracker.len() < n
    })
}

pub fn collect_past_n_days(n: i64) -> BootSessionFilter {
    Box::new(move |entry, _| {
        let days = (Utc::now() - entry.start_time).num_days();
        trace!("Checking if {} < {}", days, n);

        days < n
    })
}



// Move towards the `head` of the journal until we find the first event generated for a boot_id.
fn goto_first_boot_event(journal: &mut Journal, target_boot_id: &str) -> Result<(), Errors> {
    debug!("Searching first boot event for {}", target_boot_id);

    while let Ok(id) = journal.previous() {
        match journal.get_data("_BOOT_ID")? {
            Some(e) => {
                if !std::str::from_utf8(e.data())?.contains(target_boot_id) {
                    debug!("{} did not contain {}", std::str::from_utf8(e.data())?, target_boot_id);
                    journal.next()?;
                    return Ok(());
                }
            }
            None => return Err(Errors::NoBootID.into()),
        }

        // safe guard to not have infinite loops
        if id == 0 {
            return Err(Errors::JournalEOF.into());
        }

    }

    journal.next()?;
    Ok(())
}

// Find the first event of every boot sessions starting from journal tail. Stop collecting events
// when filter returns `false`
fn find_all_sessions(journal: &mut Journal, tracker: &mut BTreeMap<String, BootEntry>, filter: BootSessionFilter) -> Result<(), Errors> {
    // the first event with _SOURCE_MONOTONIC_TIMESTAMP = 0 means we're booting
    journal.match_add("_SOURCE_MONOTONIC_TIMESTAMP", "0")?;    journal.seek_tail()?;

    while let Some(journal_entry) = journal.previous_entry()? {
        if let Some(boot_id) = journal_entry.get("_BOOT_ID") {
            debug!("Current entry: {:?}", journal_entry);

            match goto_first_boot_event(journal, boot_id.as_str()) {
                Err(Errors::JournalEOF) => break,
                Ok(_) => { /* do nothing */ }
                Err(e) => return Err(e)
            };

            let start_time = DateTime::<Utc>::from(journal.timestamp()?);
            let entry = BootEntry{
                boot_id: boot_id.clone(),
                end_time: start_time.clone(),
                start_time,
            };

            if !filter(&entry, &tracker) {
                return Ok(());
            }

            if !tracker.contains_key(boot_id.as_str()) {
                debug!("inserting {} {}", boot_id, start_time.to_string());
                tracker.insert(boot_id.to_owned(), entry);
            }
        }
    }

    journal.match_flush()?; // cleanup
    Ok(())
}

// For every boot id, seek journal tail (while filtering by _BOOT_ID) in order to find the end_time
// of each session.
fn amend_all_sessions_end_time(journal: &mut Journal, tracker: &mut BTreeMap<String, BootEntry>) -> Result<(), Errors> {

    for (boot_id, entry) in tracker.iter_mut() {
        journal.match_flush()?;
        journal.match_add("_BOOT_ID", boot_id.as_str())?;

        // move to last entry for _BOOT_ID
        journal.seek_tail()?;
        journal.previous()?;

        let end_time = DateTime::<Utc>::from(journal.timestamp()?);
        debug!("Adding {} to {} (end_time)", end_time.to_string(), boot_id);
        entry.end_time = end_time;
    }

    Ok(())
}


// Get boot entries and their start/end time (use seek_head/seek_tail to increase efficiency)
// This function uses filters and seeks a lot. All matches added to the journal are flushed at
// the end and we also seek tail to reset the cursor to the start of the journal.
pub fn find_sessions(journal: &mut Journal, tracker: &mut BTreeMap<String, BootEntry>, filter: BootSessionFilter) -> Result<(), Errors> {
    find_all_sessions(journal, tracker, filter)?;
    amend_all_sessions_end_time(journal, tracker)?;

    // clean up filters
    journal.match_flush()?;
    journal.seek_tail()?;
    Ok(())
}

// This function prints (hopefully in order!!) boot_records in a nice little table
// directly to stdout. Writting errors can occur, but should not happen frequently
// (hopefully).
pub fn print_boot_entries(boot_records: Vec<(&String, &BootEntry)>) -> Result<(), Errors> {
    let mut builder = String::new();
    let header = format!(" |{:^34}|{:^37}|{:^12}|\n", "Boot ID", "Started On", "Lasted for");
    let length = header.len();

    // print header
    builder.write_str(header.as_str())?;

    // write separation line between header and rows
    builder.write_str(
        format!(" {}\n", "-".repeat(length-2)).as_str()
    )?;

    // print rows
    for (boot_id, boot_entry) in  boot_records {
        let duration = &boot_entry.end_time.signed_duration_since(boot_entry.start_time);
        let hours = duration.num_hours();
        let minutes = duration.num_minutes() - (hours * 60);
        let time = format!("{}h {:02}m", hours, minutes);

        builder.write_str(
            format!(" |{:^34}|{:^37}|{:^12}|\n",
                    boot_id, boot_entry.start_time.with_timezone(&Local).format("%B %d %Y %r"), time
            ).as_str()
        )?;
    }

    // footer
    builder.write_str(
        format!(" {}\n", "-".repeat(length-2)).as_str()
    )?;

    // print to stdout
    println!("{}", builder.bold());
    Ok(())
}