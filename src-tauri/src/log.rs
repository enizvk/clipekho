//! The troubleshooting log of the running app. See `clipekho_core::log` for what it can hold.
use std::sync::OnceLock;

use clipekho_core::Error;
use clipekho_core::log::{Log, Value};
use clipekho_core::settings::Settings;
use clipekho_platform as os;
use tauri::{AppHandle, Manager};

use crate::state::{Shared, data_dir, now, shared};

static LOG: OnceLock<Log> = OnceLock::new();

pub fn get() -> Option<&'static Log> {
    LOG.get()
}

pub fn note(event: &'static str, facts: &[(&'static str, Value)]) {
    if let Some(l) = get() {
        l.note(now(), event, facts);
    }
}

/// The kind of error and its database code, without the message
pub fn failed(event: &'static str, e: &Error) {
    note(event, &[("why", e.code().into()), ("code", e.number().into())]);
}

pub fn start(app: &AppHandle) {
    let Ok(dir) = data_dir(app) else { return };
    if LOG.set(Log::open(&dir)).is_err() {
        return;
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // The message could quote a clip, so only the place in our code is kept
        note(
            "crash",
            &[("line", info.location().map_or(0, |l| u64::from(l.line())).into())],
        );
        before(info);
    }));
    header(app);
}

/// What a bug report needs to know about this copy
pub fn header(app: &AppHandle) {
    let (major, minor) = os::version();
    note(
        "started",
        &[
            ("version", env!("CARGO_PKG_VERSION").into()),
            ("os", std::env::consts::OS.into()),
            ("os_major", major.into()),
            ("os_minor", minor.into()),
            ("cpu", std::env::consts::ARCH.into()),
            ("can_paste", os::can_paste(false).into()),
        ],
    );
    if let Some(s) = app.try_state::<Shared>() {
        settings(&s.settings());
    }
}

pub fn settings(s: &Settings) {
    note(
        "settings",
        &[
            ("direct", s.direct.into()),
            ("paused", s.paused.into()),
            ("on_top", s.on_top.into()),
            ("preview", s.preview.into()),
            ("frosted", s.frosted.into()),
            ("hide_from_capture", s.hide_from_capture.into()),
            ("tray", s.tray.into()),
            ("interval", s.interval.into()),
            ("scale", u64::from(s.scale).into()),
            ("max", u64::from(s.max).into()),
            ("skip_private", s.exclusions.other.concealed.into()),
        ],
    );
}

/// Something the UI asked for did not work
pub fn command_failed(app: &AppHandle, command: &str) {
    let known = crate::commands::NAMES
        .iter()
        .find(|n| **n == command)
        .copied()
        .unwrap_or("other");
    note(
        "command_failed",
        &[
            ("command", known.into()),
            ("clips", (shared(app).history().count() as u64).into()),
        ],
    );
}
