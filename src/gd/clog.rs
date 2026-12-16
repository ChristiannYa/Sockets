use crate::{flog::FileLog, util::now};
use godot::{global::godot_print, prelude::*};
use std::{fmt::Arguments, path::PathBuf, sync::LazyLock};

const ENV_VAR: &str = "CLIENT_LOG";

static FILE: LazyLock<FileLog> = LazyLock::new(|| {
    let path = std::env::var_os(ENV_VAR).map(PathBuf::from);
    FileLog::open(path.as_deref())
});

pub fn write(args: Arguments) {
    if !FILE.write(args) {
        godot_print!("[{}] {}", now(), args);
    }
}

macro_rules! clog {
    ($($arg:tt)*) => {
        $crate::gd::clog::write(format_args!($($arg)*))
    };
}
pub(crate) use clog;

#[derive(GodotClass)]
#[class(base = RefCounted, no_init, rename = RsClientLog)]
pub struct ClientLog;

#[godot_api]
impl ClientLog {
    #[func]
    fn line(m: GString) { write(format_args!("{m}")) }
}
