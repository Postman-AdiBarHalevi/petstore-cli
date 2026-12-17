//! Where the lines of `--debug` go besides standard error. `PETSTORE_LOG` turns the lines on without the flag, and
//! `PETSTORE_LOG_FILE` names a directory that also gets them, in a file for each day, one JSON object to a line. A line is
//! what `debug` already writes, so a file never holds a secret.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;

const FILTER_VARIABLE: &str = "PETSTORE_LOG";
const DIRECTORY_VARIABLE: &str = "PETSTORE_LOG_FILE";
const FILE_NAME: &str = "petstore.log";

/// Whether the filter variable asks for the lines of `--debug`.
pub fn filter_asks_for_debug() -> bool {
    asks_for_debug(std::env::var(FILTER_VARIABLE).ok().as_deref())
}

/// Whether a filter, a list of directives such as `debug` or `app=trace,warn`, asks for the lines of `--debug`: one of
/// the levels it names is `debug` or `trace`. The target before the `=` is not looked at: the lines are all the CLI's own.
fn asks_for_debug(filter: Option<&str>) -> bool {
    filter.is_some_and(|filter| {
        filter.split(',').any(|directive| {
            let level = directive.rsplit('=').next().unwrap_or_default().trim();
            level.eq_ignore_ascii_case("debug") || level.eq_ignore_ascii_case("trace")
        })
    })
}

/// The file of the day in the log directory, when there is one. The day is the one the CLI started on: a run that crosses
/// midnight UTC keeps writing to the same file, with the time of each line.
pub struct Log {
    file: Option<File>,
}

impl Log {
    pub fn none() -> Self {
        Self { file: None }
    }

    /// Opens the file when the directory variable names a directory. A directory that cannot be written is told once and
    /// does not stop the command.
    pub fn from_environment() -> Self {
        let Some(directory) =
            std::env::var_os(DIRECTORY_VARIABLE).filter(|value| !value.is_empty())
        else {
            return Self::none();
        };
        match open(Path::new(&directory), now()) {
            Ok(file) => Self { file: Some(file) },
            Err(error) => {
                eprintln!("warning: {DIRECTORY_VARIABLE} is set, but the log file cannot be written: {error}");
                Self::none()
            }
        }
    }

    pub fn is_open(&self) -> bool {
        self.file.is_some()
    }

    /// Adds a line to the file. A write that fails is dropped: logging must not fail the command it logs.
    pub(crate) fn record(&self, message: &str) {
        let Some(mut file) = self.file.as_ref() else {
            return;
        };
        let line = format!(
            "{}\n",
            json!({ "time": timestamp(now()), "level": "debug", "message": message })
        );
        let _ = file.write_all(line.as_bytes());
    }
}

fn open(directory: &Path, seconds: u64) -> std::io::Result<File> {
    fs::create_dir_all(directory)?;
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(directory.join(format!("{FILE_NAME}.{}", date(seconds))))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// The UTC date of a moment, `2026-11-21`.
fn date(seconds: u64) -> String {
    let (year, month, day) = civil_date(seconds / 86_400);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The UTC time of a moment, `2026-11-21T17:03:33Z`.
fn timestamp(seconds: u64) -> String {
    let rest = seconds % 86_400;
    format!(
        "{}T{:02}:{:02}:{:02}Z",
        date(seconds),
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

/// The year, month and day of a number of days since 1970-01-01 (Howard Hinnant's `civil_from_days`). The days are
/// unsigned, so a moment before the epoch is not a valid input: `now()` never gives one.
fn civil_date(days: u64) -> (u64, u64, u64) {
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    (year, month, day)
}
