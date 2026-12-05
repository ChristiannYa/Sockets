use bitp::{flog::FileLog, util::now};
use std::{fmt::Arguments, path::Path, sync::LazyLock};

/// In `.logs/udp/` next to this crate's folder, on the machine the server was
/// built on (the server's own machine)
const PATH: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/../.logs/udp/server.log");

/// Opened (and emptied) on first use, or by [`open`]
static FILE: LazyLock<FileLog> =
    LazyLock::new(|| FileLog::open(Some(Path::new(PATH))));

/// Opens the log now, so a run that logs nothing doesn't keep the old lines
pub fn open() { LazyLock::force(&FILE); }

/// Writes to the log file, or prints when it has no file
pub fn write(args: Arguments) {
    if !FILE.write(args) {
        println!("[{}] {}", now(), args);
    }
}

macro_rules! slog {
    ($($arg:tt)*) => {
        $crate::slog::write(format_args!($($arg)*))
    };
}
pub(crate) use slog;
