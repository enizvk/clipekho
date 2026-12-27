//! Everything the UI can ask for.
use clipekho_core::files::{Look, look};
use clipekho_core::history::{Clear, Query};
use clipekho_core::rules::{Filter, tidy_glob};
use clipekho_core::settings::Settings;
use clipekho_core::{Kind, List, Meta, transfer};
use clipekho_platform as os;
use serde::Serialize;
use tauri::ipc::Invoke;
use tauri::{AppHandle, Emitter, WebviewWindow};
#[cfg(not(target_os = "macos"))]
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::state::{clips_changed, home, now, shared};
use crate::{keys, menu, panel, paste, update, windows};

type Reply<T = ()> = Result<T, String>;
fn say(e: impl ToString) -> String { e.to_string() }

/// Longest text sent for one row or card
const ROW_TEXT: usize = 600;
const PREVIEW_TEXT: usize = 200_000;
fn cut(s: &str, n: usize) -> String { s[..s.floor_char_boundary(n)].into() }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Start { settings: Settings, defaults: Settings, lists: Vec<List>, os: &'static str, version: String, accent: Option<String>, can_paste: bool, damaged: usize }

#[tauri::command]
fn start(app: AppHandle) -> Start {
    let s = shared(&app);
    let h = s.history();
    Start {
        settings: h.settings().clone(), defaults: Settings::default(), lists: h.lists().to_vec(), damaged: h.damaged(),
        os: if cfg!(windows) { "windows" } else { "mac" }, version: app.package_info().version.to_string(), accent: os::accent(), can_paste: os::can_paste(false),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: i64, kind: Kind, text: String, title: Option<String>, secret: Option<String>, app: Option<String>, app_id: Option<String>,
    at: i64, expires: Option<i64>, pinned: bool, list: Option<i64>, files: Vec<String>, size: u64, width: u32, height: u32, rich: bool, code: bool,
}
impl Row {
    fn new(m: &Meta, lifetime: Option<i64>) -> Self {
        Self {
            id: m.id, kind: m.kind, text: cut(&m.text, ROW_TEXT), title: m.title.clone(), secret: m.secret.clone(), app: m.app.clone(), app_id: m.app_id.clone(),
            at: m.at, expires: m.secret.as_ref().and(lifetime).map(|l| m.created + l), pinned: m.pinned, list: m.list, files: m.files.clone(),
            size: m.size, width: m.width, height: m.height, rich: m.rich, code: m.code,
        }
    }
}

#[derive(Serialize)]
struct Page { pins: Vec<Row>, clips: Vec<Row>, total: usize }

/// All pins, plus one slice of the other clips
#[tauri::command]
fn query(app: AppHandle, query: Query, offset: usize, limit: usize) -> Page {
    let s = shared(&app);
    let h = s.history();
    let life = h.settings().secrets.lifetime();
    let (pins, rest): (Vec<_>, Vec<_>) = h.query(&query).into_iter().partition(|m| m.pinned);
    Page { total: rest.len(), pins: pins.into_iter().map(|m| Row::new(m, life)).collect(), clips: rest.into_iter().skip(offset).take(limit).map(|m| Row::new(m, life)).collect() }
}

#[tauri::command]
fn full_text(app: AppHandle, id: i64) -> Reply<String> { Ok(cut(&shared(&app).history().payload(id).map_err(say)?.text.unwrap_or_default(), PREVIEW_TEXT)) }

#[derive(Serialize)]
struct FileLook { kind: &'static str, text: Option<String> }

/// What to show for the first copied file. Pictures come through clip://
#[tauri::command]
async fn file_look(app: AppHandle, id: i64) -> Reply<FileLook> {
    let files = shared(&app).history().payload(id).map_err(say)?.files;
    let look = files.first().map_or(Look::Missing, |f| look(f.as_ref()));
    let (kind, text) = match look {
        Look::Image => ("image", None),
        Look::Text(t) => ("text", Some(t)),
        Look::Folder => ("folder", None),
        Look::Missing => ("missing", None),
        Look::Other => ("other", None),
    };
    Ok(FileLook { kind, text })
}

/// Uncut, or saving an edit would lose the end
#[tauri::command]
fn edit_source(app: AppHandle, id: i64) -> Reply<String> { shared(&app).history().payload(id).map_err(say)?.text.ok_or("Only text can be edited.".into()) }

#[tauri::command]
fn paste_clip(app: AppHandle, id: i64, plain: bool) -> Reply { paste::paste(&app, id, plain) }

#[tauri::command]
fn copy_clip(app: AppHandle, id: i64, plain: bool) -> Reply {
    paste::copy(&app, id, plain)?;
    if !shared(&app).settings().on_top { panel::hide(&app); }
    windows::toast(&app, "Copied");
    Ok(())
}

/// The app that gets the paste, for the menu text
#[tauri::command]
fn target(app: AppHandle) -> Option<String> { shared(&app).target.lock().ok()?.as_ref().map(|a| a.name.clone()) }

#[tauri::command]
fn toggle_pin(app: AppHandle, id: i64) -> Reply { change(&app, |h| h.toggle_pin(id)) }
#[tauri::command]
fn set_title(app: AppHandle, id: i64, title: String) -> Reply { change(&app, |h| h.set_title(id, &title)) }
#[tauri::command]
fn edit_text(app: AppHandle, id: i64, text: String) -> Reply { change(&app, |h| h.edit_text(id, &text)) }
#[tauri::command]
fn set_list(app: AppHandle, id: i64, list: Option<i64>) -> Reply { change(&app, |h| h.set_list(id, list)) }
#[tauri::command]
fn remove_clip(app: AppHandle, id: i64) -> Reply { change(&app, |h| h.remove(id, now())) }
#[tauri::command]
fn restore_clip(app: AppHandle) -> Reply<bool> { change(&app, |h| h.restore(now())) }
#[tauri::command]
fn add_list(app: AppHandle, name: String, color: String, clip: Option<i64>) -> Reply {
    change(&app, |h| { let l = h.add_list(&name, &color)?; clip.map_or(Ok(()), |c| h.set_list(c, Some(l))) })
}
#[tauri::command]
fn remove_list(app: AppHandle, id: i64) -> Reply { change(&app, |h| h.remove_list(id)) }

fn change<T>(app: &AppHandle, f: impl FnOnce(&mut clipekho_core::history::History) -> clipekho_core::Result<T>) -> Reply<T> {
    let done = f(&mut shared(app).history()).map_err(say)?;
    clips_changed(app);
    Ok(done)
}

#[tauri::command]
fn lists(app: AppHandle) -> Vec<List> { shared(&app).history().lists().to_vec() }

#[tauri::command]
async fn would_clear(app: AppHandle, ranges: Vec<Clear>) -> Vec<usize> { let s = shared(&app); let h = s.history(); ranges.iter().map(|r| h.would_clear(r)).collect() }

#[tauri::command]
async fn clear(app: AppHandle, range: Clear) -> Reply {
    let n = change(&app, |h| h.clear(&range))?;
    windows::toast(&app, &format!("Deleted {n} clip{}", if n == 1 { "" } else { "s" }));
    Ok(())
}

#[tauri::command]
fn would_trim(app: AppHandle, settings: Settings) -> Reply<usize> { settings.check().map_err(say)?; Ok(shared(&app).history().would_trim(&settings, now())) }

#[tauri::command]
fn set_settings(app: AppHandle, settings: Settings) -> Reply<usize> { apply(&app, settings) }

fn apply(app: &AppHandle, mut new: Settings) -> Reply<usize> {
    let s = shared(app);
    let old = s.settings();
    // A window may hold an older copy, from before the user moved the panel
    new.keep_places(&old);
    new.check().map_err(say)?;
    let filter = Filter::new(&new.exclusions, &home(app)).map_err(say)?;
    if new.keys != old.keys && let Err(e) = keys::register_all(app, &new.keys) {
        let _ = keys::register_all(app, &old.keys);
        return Err(e);
    }
    // Debug builds must not add themselves to the login items
    if new.login != old.login && !cfg!(debug_assertions) {
        #[cfg(target_os = "macos")]
        os::set_login(new.login)?;
        #[cfg(not(target_os = "macos"))]
        { let auto = app.autolaunch(); (if new.login { auto.enable() } else { auto.disable() }).map_err(say)?; }
    }
    let trimmed = s.history().set_settings(new.clone(), now()).map_err(say)?;
    if let Ok(mut f) = s.filter.lock() { *f = filter; }
    if new.theme != old.theme { windows::theme(app, new.theme); }
    if new.scale != old.scale { panel::rescale(app, new.zoom()); windows::rescale(app, new.zoom()); }
    let _ = app.emit("settings", &new);
    if trimmed > 0 { clips_changed(app); }
    if (new.tray, new.paused) != (old.tray, old.paused) { menu::refresh_tray(app); }
    if (new.style, new.dense, new.preview, new.open_at, new.scale) != (old.style, old.dense, old.preview, old.open_at, old.scale) { panel::refit(app, new.scale == old.scale); }
    Ok(trimmed)
}

pub fn toggle_pause(app: &AppHandle) {
    let mut s = shared(app).settings();
    s.paused = !s.paused;
    let text = if s.paused { "Capture paused" } else { "Capture resumed" };
    windows::toast(app, apply(app, s).err().as_deref().unwrap_or(text));
}

#[tauri::command]
fn export_settings(app: AppHandle) {
    let bytes = transfer::export(&shared(&app).settings());
    let a = app.clone();
    app.dialog().file().set_file_name("Clipekho settings.json").add_filter("JSON", &["json"]).save_file(move |to| {
        let Some(path) = to.and_then(|t| t.into_path().ok()) else { return };
        windows::toast(&a, &match std::fs::write(&path, &bytes) { Ok(()) => "Settings exported".into(), Err(e) => format!("Could not export: {e}") });
    });
}

#[derive(Serialize)]
struct Imported { settings: Settings, deletes: usize }

/// Reads and checks a file. The UI asks the user before it applies anything.
#[tauri::command]
async fn read_settings_file(app: AppHandle) -> Reply<Option<Imported>> {
    const MAX: u64 = 1024 * 1024;
    let Some(path) = app.dialog().file().add_filter("JSON", &["json"]).blocking_pick_file().and_then(|f| f.into_path().ok()) else { return Ok(None) };
    if std::fs::metadata(&path).map_err(say)?.len() > MAX { return Err("This is not a Clipekho settings file.".into()); }
    let s = shared(&app);
    let settings = transfer::import(&std::fs::read(&path).map_err(say)?, &s.settings()).map_err(say)?;
    let deletes = s.history().would_trim(&settings, now());
    Ok(Some(Imported { settings, deletes }))
}

/// Global shortcuts would fire while the user records one
#[tauri::command]
fn recording(app: AppHandle, on: bool) -> Reply { if on { keys::pause(&app); Ok(()) } else { keys::register(&app) } }

#[tauri::command]
fn tidy_pattern(pattern: String) -> Reply<String> { tidy_glob(&pattern).map_err(say) }
#[tauri::command]
fn which_pattern(patterns: Vec<String>, name: String) -> Option<String> { clipekho_core::rules::first_match(&patterns, &name) }

#[derive(Serialize)]
struct AppRow { id: String, name: String }
#[tauri::command]
fn running_apps() -> Vec<AppRow> { os::running_apps().into_iter().map(|a| AppRow { id: a.id, name: a.name }).collect() }

#[tauri::command]
fn show_menu(app: AppHandle, window: WebviewWindow, items: Vec<menu::Item>) -> Reply { menu::popup(&app, &window, &items).map_err(say) }

#[tauri::command]
fn drag(app: AppHandle, window: tauri::WebviewWindow) { if window.label() == "settings" { let _ = window.start_dragging(); } else { panel::drag(&app); } }
#[tauri::command]
fn resize(app: AppHandle, phase: String, edge: String) { panel::resize_by_hand(&app, &phase, &edge); }
#[tauri::command]
fn hide(app: AppHandle) { panel::hide(&app); }
#[tauri::command]
fn open_settings(app: AppHandle) { panel::hide(&app); windows::settings(&app); }
#[tauri::command]
fn open_dialog(app: AppHandle, page: String) { windows::dialog(&app, page); }
#[tauri::command]
fn close_me(window: WebviewWindow) -> Reply { window.close().map_err(say) }
#[tauri::command]
fn allow_paste() -> bool { os::can_paste(true) }

/// Only these pages. The UI picks a name, never an address.
#[tauri::command]
fn open_page(app: AppHandle, page: String) -> Reply {
    let url = match page.as_str() {
        "repo" => "https://github.com/enizvk/clipekho",
        "sponsor" => "https://github.com/sponsors/enizvk",
        _ => return Err("Unknown page.".into()),
    };
    app.opener().open_url(url, None::<&str>).map_err(say)
}

#[tauri::command]
fn open_link(app: AppHandle, id: i64) -> Reply {
    let h = shared(&app).history().payload(id).map_err(say)?.text.unwrap_or_default();
    let url = h.trim();
    let web = url.get(..8).is_some_and(|s| s.eq_ignore_ascii_case("https://")) || url.get(..7).is_some_and(|s| s.eq_ignore_ascii_case("http://"));
    // Other schemes can start apps
    if !web || url.contains(char::is_whitespace) { return Err("Only web links can be opened.".into()); }
    panel::hide(&app);
    app.opener().open_url(url, None::<&str>).map_err(say)
}

#[tauri::command]
fn reveal(app: AppHandle, id: i64) -> Reply {
    let files = shared(&app).history().payload(id).map_err(say)?.files;
    panel::hide(&app);
    app.opener().reveal_items_in_dir(files).map_err(say)
}

#[tauri::command]
fn save_file(app: AppHandle, id: i64) -> Reply {
    let p = shared(&app).history().payload(id).map_err(say)?;
    let (name, ext, bytes) = match (p.image, p.text) {
        (Some(i), _) => ("Image.png", "png", i),
        (_, Some(t)) => ("Text.txt", "txt", t.into_bytes()),
        _ => return Err("This clip can't be saved as a file.".into()),
    };
    panel::hide(&app);
    let a = app.clone();
    app.dialog().file().set_file_name(name).add_filter(ext.to_uppercase(), &[ext]).save_file(move |to| {
        let Some(path) = to.and_then(|t| t.into_path().ok()) else { return };
        windows::toast(&a, &match std::fs::write(&path, &bytes) { Ok(()) => "Saved".into(), Err(e) => format!("Could not save: {e}") });
    });
    Ok(())
}

/// There is no release server yet, so say so instead of pretending to check
#[tauri::command]
async fn check_updates(app: AppHandle) -> Reply<Option<String>> { Ok(update::newer(&app).await?.map(|u| u.version)) }

#[tauri::command]
async fn install_update(app: AppHandle) -> Reply {
    let found = update::newer(&app).await?.ok_or("This is already the newest version.")?;
    update::install(found).await?;
    app.restart()
}

pub fn all() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        start, query, full_text, file_look, edit_source, paste_clip, copy_clip, target, toggle_pin, set_title, edit_text, set_list, remove_clip, restore_clip,
        add_list, remove_list, lists, would_clear, clear, would_trim, set_settings, recording, tidy_pattern, which_pattern, running_apps, show_menu,
        drag, resize, hide, open_settings, open_dialog, close_me, allow_paste, open_link, open_page, reveal, save_file, check_updates, install_update,
        export_settings, read_settings_file
    ]
}
