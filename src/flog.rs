use crate::util::now;
use std::{
    fmt::Arguments,
    fs::{self, File},
    io::Write,
    path::Path,
    sync::Mutex,
};

/// A log file that gets one timestamped line per write.
pub struct FileLog(Mutex<Option<File>>);

impl FileLog {
    /// Empties the file at `path`, making its folder if missing.
    /// With no `path`, or when the file can't be opened, every write fails
    pub fn open(path: Option<&Path>) -> Self {
        let file = path.and_then(|p| {
            if let Some(dir) = p.parent() {
                let _ = fs::create_dir_all(dir);
            }
            File::create(p)
                .inspect_err(|e| {
                    eprintln!("flog: cannot open {}: {e}", p.display())
                })
                .ok()
        });
        Self(Mutex::new(file))
    }

    /// Writes the whole line in one call, so lines never mix.
    /// `false` when there is no file
    pub fn write(&self, args: Arguments) -> bool {
        let Ok(mut file) = self.0.lock() else {
            return false;
        };
        let Some(f) = file.as_mut() else {
            return false;
        };
        let line = format!("[{}] {}\n", now(), args);
        f.write_all(line.as_bytes()).is_ok()
    }
}
