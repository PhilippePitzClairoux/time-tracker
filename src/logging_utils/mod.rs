use chrono::Local;
use clap::builder::{PossibleValue, PossibleValuesParser};
use fern::colors::{Color, ColoredLevelConfig};
use log::{LevelFilter};
use std::error::Error;

pub fn possible_log_levels() -> PossibleValuesParser {
    PossibleValuesParser::new(
        LevelFilter::iter()
            .map(|l| PossibleValue::new(l.as_str()))
            .collect::<Vec<_>>()
    )
}

pub fn setup_logging(log_level: &String) -> Result<(), Box<dyn Error>> {
    let colors = ColoredLevelConfig::new()
        .info(Color::BrightGreen)
        .error(Color::Red)
        .warn(Color::Yellow)
        .debug(Color::Magenta)
        .trace(Color::Cyan);

    let actual_log_level = log_level.parse::<LevelFilter>()?;

    fern::Dispatch::new()
        .format(move |out, message, record| {
            out.finish(format_args!(
                "[{}] {} ({}) => {}",
                colors.color(record.level()),
                Local::now().to_rfc3339(),
                record.target(),
                message
            ))
        })
        .level(actual_log_level)
        .chain(std::io::stdout())
        .apply().expect("could not initialize logging");

    Ok(())
}