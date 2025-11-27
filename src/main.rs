use std::collections::BTreeMap;
use std::time::Instant;
use systemd::journal::{OpenOptions};
use clap::{Parser};
use boot_tracker::{find_sessions, print_journal_entries, BootEntry};

#[derive(Debug, Parser)]
#[command(author="Philippe Pitz Clairoux", version="1.0", about="List systemd boots, their ID and their duration!")]
struct Arguments {

    /// Maximum number of boots to list (can take a long time if yous tore alot of logs locally)
    #[arg(short, long, default_value_t = usize::MAX)]
    max_boots: usize,

    /// Calculate specified boot id duration
    #[arg(short, long, default_value = Option::None, exclusive = true)]
    boot_id: Option<String>,

    /// Calculate current session time
    #[arg(short, long, default_value_t = false, exclusive = true)]
    current_session: bool,
}

fn anounce(target_record :usize) {
    let message: String = match target_record {
        usize::MAX => "all".to_owned(),
        1 => "one".to_owned(),
        other => other.to_string()
    };

    println!("Searching systemd journal for the last {} boot...\n", message)
}

fn main() {
    // parse args!
    let mut args = Arguments::parse();

    // get all boot events
    let mut boot_tracker: BTreeMap<String, BootEntry> = BTreeMap::new();

    let mut journal = OpenOptions::default()
        .all_namespaces(true)
        .open().expect("could not open journal");

    if let Some(boot_id) = args.boot_id {
        journal.match_add("_BOOT_ID", boot_id)
            .expect("could not add journal filter for specified boot id");
    }

    if args.current_session {
        args.max_boots = 1;
    }

    // announce what we're doing
    println!("Searching systemd journal for the last {} boot...\n", args.max_boots);

    // get boot entries (and time execution)!
    let start = Instant::now();
    find_sessions(&mut journal, &mut boot_tracker, args.max_boots).expect("could not build boot records");

    let mut sorted_boot_tracker = boot_tracker.iter().collect::<Vec<_>>();
    sorted_boot_tracker.sort_by_key(move |(_, entry)| {
        entry.start_time
    });

   print_journal_entries(sorted_boot_tracker)
       .expect("could not print boot records");

    println!("A total of {} record(s) was displayed (took {}ms)",
             boot_tracker.len(), start.elapsed().as_millis());
}
