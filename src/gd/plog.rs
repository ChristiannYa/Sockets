use crate::{flog::FileLog, util::now};
use godot::{global::godot_print, prelude::*};
use std::{fmt::Arguments, path::PathBuf, sync::LazyLock};

const ENV_VAR: &str = "PLAYER_LOG";

static FILE: LazyLock<FileLog> = LazyLock::new(|| {
    let path = std::env::var_os(ENV_VAR).map(PathBuf::from);
    FileLog::open(path.as_deref())
});

pub fn write(args: Arguments) {
    if !FILE.write(args) {
        godot_print!("[{}] {}", now(), args);
    }
}

macro_rules! plog {
    ($($arg:tt)*) => {
        $crate::gd::plog::write(format_args!($($arg)*))
    };
}
pub(crate) use plog;

#[derive(GodotClass)]
#[class(base = RefCounted, no_init)]
pub struct PlayerLog;

#[godot_api]
impl PlayerLog {
    #[func]
    fn line(m: GString) { write(format_args!("{m}")) }
}
