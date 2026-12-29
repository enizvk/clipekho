//! A log for bug reports, off until the user turns it on.
//! It can't take a `String`, only words from our own code, numbers and yes or no. So no clip, password,
//! file name, search or error text can end up in it.
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

const MAX: usize = 1024 * 1024;

#[derive(Clone, Copy)]
pub enum Value {
    Word(&'static str),
    Number(u64),
    Flag(bool),
}
impl From<&'static str> for Value {
    fn from(v: &'static str) -> Self {
        Self::Word(v)
    }
}
impl From<u64> for Value {
    fn from(v: u64) -> Self {
        Self::Number(v)
    }
}
impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Self::Flag(v)
    }
}

pub struct Log {
    file: PathBuf,
    /* exists while the log is on, so a history that can't open is logged too */ marker: PathBuf,
    on: AtomicBool,
    writing: Mutex<()>,
}

impl Log {
    pub fn open(dir: &Path) -> Self {
        let marker = dir.join("clipekho.log.on");
        Self {
            file: dir.join("clipekho.log"),
            on: marker.exists().into(),
            marker,
            writing: Mutex::new(()),
        }
    }

    pub fn on(&self) -> bool {
        self.on.load(Relaxed)
    }

    pub fn turn(&self, on: bool) -> std::io::Result<()> {
        if on {
            fs::write(&self.marker, "")?
        } else {
            gone(fs::remove_file(&self.marker))?
        }
        self.on.store(on, Relaxed);
        Ok(())
    }

    /// `at` is in milliseconds. A log that can't be written must never break the app, so it fails silently.
    pub fn note(&self, at: i64, event: &'static str, facts: &[(&'static str, Value)]) {
        if !self.on() {
            return;
        }
        let mut line = format!("{} {event}", stamp(at));
        for (name, value) in facts {
            line += &match value {
                Value::Word(w) => format!(" {name}={w}"),
                Value::Number(n) => format!(" {name}={n}"),
                Value::Flag(f) => format!(" {name}={}", if *f { "yes" } else { "no" }),
            };
        }
        line.push('\n');
        let _one = self.writing.lock().unwrap_or_else(|e| e.into_inner());
        let _ = self.make_room();
        let _ = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.file)
            .and_then(|mut f| f.write_all(line.as_bytes()));
    }

    /// Keeps the newer half of a full log
    fn make_room(&self) -> std::io::Result<()> {
        if fs::metadata(&self.file)?.len() < MAX as u64 {
            return Ok(());
        }
        let all = fs::read(&self.file)?;
        let half = &all[all.len() - MAX / 2..];
        fs::write(
            &self.file,
            half.iter()
                .position(|b| *b == b'\n')
                .map_or(&[][..], |i| &half[i + 1..]),
        )
    }

    pub fn size(&self) -> u64 {
        fs::metadata(&self.file).map_or(0, |m| m.len())
    }
    pub fn read(&self) -> Option<Vec<u8>> {
        fs::read(&self.file).ok()
    }
    pub fn delete(&self) -> std::io::Result<()> {
        let _one = self.writing.lock().unwrap_or_else(|e| e.into_inner());
        gone(fs::remove_file(&self.file))
    }
}

fn gone(r: std::io::Result<()>) -> std::io::Result<()> {
    r.or_else(|e| {
        if e.kind() == ErrorKind::NotFound {
            Ok(())
        } else {
            Err(e)
        }
    })
}

/// The exact size of a copied password is its length, so the log only gets a range
pub fn size(bytes: u64) -> &'static str {
    match bytes {
        0..1024 => "under_1_KB",
        1024..1_048_576 => "under_1_MB",
        _ => "over_1_MB",
    }
}

/// UTC, such as 2026-12-29T10:37:12.204Z
pub fn stamp(ms: i64) -> String {
    let (days, rest) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000));
    // Days to a date, with years that start in March so the leap day comes last
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1000 % 60,
        rest % 1000
    )
}
