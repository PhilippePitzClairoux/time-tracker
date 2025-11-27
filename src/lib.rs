use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{Debug, Write};
use chrono::{DateTime, Local, Utc};
use std::string::String;
use serde::{Deserialize, Serialize};
use systemd::Journal;

#[derive(
    Serialize, Deserialize,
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


// Move towards the `head` of the journal until we find the first event generated for a boot_id.
pub fn goto_first_boot_event(journal: &mut Journal, target_boot_id: &str) -> Result<(), Box<dyn Error>> {
    while let Ok(_) = journal.previous() {
        match journal.enumerate_data()? {
            Some(e) => {
                if !std::str::from_utf8(e.data())?.contains(target_boot_id) {
                    journal.next()?;
                    return Ok(());
                }
            }
            None => break,
        }
    }

    Ok(())
}

// Find all boot id(s) starting from journal `tail`. Filter events that have a  `_SOURCE_MONOTONIC_TIMESTAMP = 0`
// to find all boot id(s) and their start time (SOURCE_MONOTONIC_TIMESTAMP is the offset in seconds since boot)
pub fn find_all_boot_id(journal: &mut Journal, tracker: &mut BTreeMap<String, BootEntry>, max_entries: usize) -> Result<(), Box<dyn Error>> {
    journal.match_add("_SOURCE_MONOTONIC_TIMESTAMP", "0")?;// get start events only
    journal.seek_tail()?;

    while let Some(journal_entry) = journal.previous_entry()? {
        if let Some(boot_id) = journal_entry.get("_BOOT_ID") {
            goto_first_boot_event(journal, boot_id.as_str())?;
            let start_time = DateTime::<Utc>::from(journal.timestamp()?);

            if !tracker.contains_key(boot_id.as_str()) {
                tracker.insert(boot_id.to_owned(), BootEntry{
                    boot_id: boot_id.clone(),
                    end_time: start_time.clone(),
                    start_time,
                });
            }
        }

        if tracker.len() >= max_entries {
            return Ok(());
        }

    }

    journal.match_flush()?; // cleanup
    Ok(())
}

// For every boot id, seek journal tail for everyone of them in order to find the end_time
// of that session.
pub fn amend_all_boot_end_time(journal: &mut Journal, tracker: &mut BTreeMap<String, BootEntry>) -> Result<(), Box<dyn Error>> {

    for (boot_id, entry) in tracker.iter_mut() {
        journal.match_flush()?;
        journal.match_add("_BOOT_ID", boot_id.as_str())?;

        // move to last entry for _BOOT_ID
        journal.seek_tail()?;
        journal.previous()?;

        let end_time = DateTime::<Utc>::from(journal.timestamp()?);
        entry.end_time = end_time;
    }

    Ok(())
}

// Get all boot entries and their start/end time (use seek_head/seek_tail to increase efficiency)
// This function uses filters and seeks alot. All matches are flushed at the end and we also seek tail
// to reset the cursor to the start of the journal.
pub fn find_sessions(journal: &mut Journal, tracker: &mut BTreeMap<String, BootEntry>, max_entries: usize) -> Result<(), Box<dyn Error>> {
    find_all_boot_id(journal, tracker, max_entries)?;
    amend_all_boot_end_time(journal, tracker)?;

    journal.match_flush()?;
    journal.seek_tail()?;
    Ok(())
}

// This function prints (hopefully in order!!) boot_records in a nice little table
// directly to stdout. Writting errors can occur, but should not happen frequently
// (hopefully).
pub fn print_journal_entries(boot_records: Vec<(&String, &BootEntry)>) -> Result<(), Box<dyn std::error::Error>> {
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
                    boot_id, boot_entry.start_time.with_timezone(&Local).to_string(), time
            ).as_str()
        )?;
    }

    // footer
    builder.write_str(
        format!(" {}\n", "-".repeat(length-2)).as_str()
    )?;

    // print to stdout
    println!("{}", builder);
    Ok(())
}