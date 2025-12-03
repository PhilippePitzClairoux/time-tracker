mod logging_utils;
mod journal_utils;

use std::collections::BTreeMap;
use std::time::Instant;
use systemd::journal::{OpenOptions};
use clap::{Parser};
use journal_utils::{find_sessions, print_boot_entries, BootEntry};
use log::{info, trace};
use crate::journal_utils::{BootSessionFilter, collect_up_to_n_sessions, collect_past_n_days};
use crate::logging_utils::{possible_log_levels, setup_logging};


#[derive(Debug, Parser)]
#[command(author="Philippe Pitz Clairoux", version="1.0", about="List systemd boots, their ID and their duration!")]
struct Arguments {

    /// Maximum number of boots to list (can take a long time if yous tore alot of logs locally)
    #[arg(short, long, default_value_t = usize::MAX, exclusive = true)]
    max_boots: usize,

    /// Calculate specified boot id duration
    #[arg(short, long, default_value = Option::None, exclusive = true)]
    boot_id: Option<String>,

    /// Calculate current session time
    #[arg(short, long, default_value_t = false, exclusive = true)]
    current_session: bool,

    /// Set log level
    #[arg(short, default_value_t = String::from("INFO"), value_parser = possible_log_levels())]
    log_level: String,

    /// Get all sessions up to `days` in the past
    #[arg(short, long, exclusive = true, default_value = Option::None)]
    days: Option<i64>
}

fn get_filter(args: &Arguments) -> BootSessionFilter {

    if args.days.is_some() {
        let days = args.days.unwrap();
        announce(format!("past {} days", days).as_str());
        return collect_past_n_days(args.days.unwrap());
    }

    if args.current_session {
        announce("current session");
        return collect_up_to_n_sessions(1);
    }

    announce(format!("up to {} events", args.max_boots).as_str());
    return collect_up_to_n_sessions(args.max_boots);
}

fn announce(message: &str) {
    info!("Searching systemd journal for: {}", message);
}

fn main() {
    // parse args!
    let args = Arguments::parse();
    setup_logging(&args.log_level)
        .expect("Failed to initialize logging.");

    // get all boot events
    let mut boot_tracker: BTreeMap<String, BootEntry> = BTreeMap::new();

    trace!("Connecting to systemd journal...");
    let mut journal = OpenOptions::default()
        .all_namespaces(true)
        .open().expect("could not open journal");

    if let Some(boot_id) = &args.boot_id {
        trace!("args.boot_id is not None; setting up filter to track {}", &boot_id);
        journal.match_add("_BOOT_ID", boot_id.to_string())
            .expect("could not add journal filter for specified boot id");
    }

    // get boot entries (and time execution)!
    let start = Instant::now();
    find_sessions(&mut journal, &mut boot_tracker, get_filter(&args)).expect("could not build boot records");

    trace!("Sorting boot_tracker by start_time...");
    let mut sorted_boot_tracker = boot_tracker.iter().collect::<Vec<_>>();
    sorted_boot_tracker.sort_by_key(move |(_, entry)| {
        entry.start_time
    });

   print_boot_entries(sorted_boot_tracker)
       .expect("could not print boot records");

    info!("A total of {} record(s) was displayed (took {}ms)",
             boot_tracker.len(), start.elapsed().as_millis());
}
