use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use clipekho_core::history::History;
use clipekho_core::rules::Filter;
use clipekho_core::settings::Settings;
use clipekho_core::{Error, Key};
use clipekho_platform::{self as os, Board};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::log;
use crate::panel::{Glide, Grip};

pub struct Shared {
    history: Mutex<History>,
    pub filter: Mutex<Filter>,
    /// The app that gets the paste
    pub target: Mutex<Option<os::App>>,
    /// Change number of our own last write, so we don't capture it
    pub own: AtomicI64,
    /// Something was copied since the panel was last open
    pub has_new: AtomicBool,
    pub dragging: AtomicBool,
    pub resizing: Mutex<Option<Grip>>,
    pub menu_open: AtomicBool,
    /// Another program is sharing or recording the screen
    pub screen_shared: AtomicBool,
    pub glide: Mutex<Glide>,
}

/// Where builds before the rename kept their data and key
const OLD_ID: &str = "dev.ekclipboard.desktop";

pub fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) }

pub fn shared(app: &AppHandle) -> State<'_, Shared> { app.state::<Shared>() }

pub fn home(app: &AppHandle) -> String { app.path().home_dir().map(|p| p.display().to_string()).unwrap_or_default() }

pub fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let mut dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    if cfg!(debug_assertions) { dir.push("dev"); }
    Ok(dir)
}

/// Debug builds can use a private clipboard, so testing leaves the real one alone.
pub fn board() -> Board {
    #[cfg(all(debug_assertions, target_os = "macos"))]
    if let Ok(name) = std::env::var("CLIPEKHO_BOARD") { return Board::named(&name); }
    Board::system()
}

impl Shared {
    pub fn open(app: &AppHandle) -> Result<Self, String> {
        let dir = data_dir(app)?;
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        // The key is copied first. Without it a moved history could not be read.
        let mut old = app.path().data_dir().map_err(|e| e.to_string())?.join(OLD_ID);
        if cfg!(debug_assertions) { old.push("dev"); }
        if !dir.join("history.db").exists() && old.join("history.db").exists() {
            copy_old_key(app)?;
            clipekho_core::adopt(&old, &dir).map_err(|e| format!("Your history could not be moved: {e}"))?;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
        }
        let db = dir.join("history.db");
        let key = key(app, &dir, db.exists())?;
        let history = History::open(&db, &key).inspect_err(|e| log::failed("history_failed", e)).map_err(|e| match e {
            Error::WrongKey => "The stored encryption key doesn't match this history. Nothing was changed.".into(),
            e => e.to_string(),
        })?;
        let filter = Filter::new(&history.settings().exclusions, &home(app)).map_err(|e| e.to_string())?;
        Ok(Self {
            history: Mutex::new(history), filter: Mutex::new(filter), target: Mutex::new(None), own: AtomicI64::new(-1),
            has_new: AtomicBool::new(true), dragging: AtomicBool::new(false), resizing: Mutex::new(None), menu_open: AtomicBool::new(false), screen_shared: AtomicBool::new(false), glide: Mutex::default(),
        })
    }

    pub fn history(&self) -> MutexGuard<'_, History> { self.history.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn settings(&self) -> Settings { self.history().settings().clone() }
}

fn key(app: &AppHandle, dir: &std::path::Path, has_history: bool) -> Result<Key, String> {
    let service = &app.config().identifier;
    // Every debug rebuild looks like a new app to the Keychain, so debug data uses a key file
    let file = dir.join("dev.key");
    let found = if cfg!(debug_assertions) { fs::read(&file).ok() } else { os::load_key(service).map_err(|e| format!("The encryption key could not be read: {e}"))? };
    if let Some(k) = found { return <[u8; 32]>::try_from(k).map(Key::from).map_err(|_| "The stored encryption key is damaged.".into()); }
    // A new key would make the old history unreadable for good, so never replace it silently
    if has_history { return Err("The encryption key is missing, so the history can't be read. Nothing was changed.".into()); }
    let k = Key::random();
    if cfg!(debug_assertions) { fs::write(&file, k.bytes()).map_err(|e| e.to_string())? } else { os::save_key(service, k.bytes())? }
    Ok(k)
}

fn copy_old_key(app: &AppHandle) -> Result<(), String> {
    let service = &app.config().identifier;
    // Debug builds keep the key in a file, which moves with the history
    if cfg!(debug_assertions) || os::load_key(service).ok().flatten().is_some() { return Ok(()); }
    let key = os::load_key(OLD_ID).map_err(|e| format!("The old encryption key could not be read: {e}"))?;
    key.map_or(Ok(()), |k| os::save_key(service, &k))
}

/// Tells every window that clips or lists changed
pub fn clips_changed(app: &AppHandle) { let _ = app.emit("clips", ()); }
