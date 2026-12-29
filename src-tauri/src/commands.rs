//! Everything the UI can ask for.
use std::path::Path;
use std::sync::Arc;

use clipekho_core::files::{self, Look, look};
use clipekho_core::fuzzy::hit;
use clipekho_core::history::{Clear, Query};
use clipekho_core::openers::{Choices, choices, type_of};
use clipekho_core::rules::{Filter, tidy_glob};
use clipekho_core::settings::{Opener, Settings};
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
use crate::{editor, keys, log, menu, panel, paste, update, windows};

type Reply<T = ()> = Result<T, String>;
fn say(e: impl ToString) -> String {
    e.to_string()
}

/// Longest text sent for one row or card
const ROW_TEXT: usize = 600;
const PREVIEW_TEXT: usize = 200_000;
fn cut(s: &str, n: usize) -> String {
    s[..s.floor_char_boundary(n)].into()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Start {
    settings: Settings,
    defaults: Settings,
    lists: Vec<List>,
    os: &'static str,
    version: String,
    accent: Option<String>,
    can_paste: bool,
    no_glass: bool,
    damaged: usize,
}

#[tauri::command]
fn start(app: AppHandle) -> Start {
    let s = shared(&app);
    let h = s.history();
    Start {
        settings: h.settings().clone(),
        defaults: Settings::default(),
        lists: h.lists().to_vec(),
        damaged: h.damaged(),
        os: if cfg!(windows) { "windows" } else { "mac" },
        version: app.package_info().version.to_string(),
        accent: os::accent(),
        can_paste: os::can_paste(false),
        no_glass: os::less_transparency(),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: i64,
    kind: Kind,
    text: String,
    title: Option<String>,
    secret: Option<String>,
    app: Option<String>,
    app_id: Option<String>,
    at: i64,
    expires: Option<i64>,
    pinned: bool,
    list: Option<i64>,
    files: Vec<String>,
    size: u64,
    width: u32,
    height: u32,
    rich: bool,
    code: bool,
    lines: u64,
    /// An image with readable text
    has_text: bool,
    /// Where the search matched inside an image
    hit: Option<[String; 3]>,
}
impl Row {
    fn new(m: &Meta, lifetime: Option<i64>, search: &str, fuzzy: bool) -> Self {
        let read = m.image_text.as_deref().filter(|t| !t.is_empty());
        Self {
            id: m.id,
            kind: m.kind,
            text: cut(&m.text, ROW_TEXT),
            title: m.title.clone(),
            secret: m.secret.clone(),
            app: m.app.clone(),
            app_id: m.app_id.clone(),
            at: m.at,
            expires: m.secret.as_ref().and(lifetime).map(|l| m.hidden_since() + l),
            pinned: m.pinned,
            list: m.list,
            files: m.files.clone(),
            size: m.size,
            width: m.width,
            height: m.height,
            rich: m.rich,
            code: m.code,
            lines: m.lines,
            has_text: read.is_some(),
            hit: read.and_then(|t| hit(t, search, fuzzy)),
        }
    }
}

#[derive(Serialize)]
struct Page {
    pins: Vec<Row>,
    clips: Vec<Row>,
    total: usize,
}

/// All pins, plus one slice of the other clips
/// Async, so the window never waits for slow work on the history. The page ignores late answers.
#[tauri::command]
async fn query(app: AppHandle, query: Query, offset: usize, limit: usize) -> Page {
    let s = shared(&app);
    let h = s.history();
    let life = h.settings().secret_lifetime();
    let row = |m: &Meta| Row::new(m, life, &query.text, h.settings().fuzzy);
    let (pins, rest): (Vec<_>, Vec<_>) = h.query(&query).into_iter().partition(|m| m.pinned);
    Page {
        total: rest.len(),
        pins: pins.into_iter().map(row).collect(),
        clips: rest.into_iter().skip(offset).take(limit).map(row).collect(),
    }
}

#[tauri::command]
async fn full_text(app: AppHandle, id: i64) -> Reply<String> {
    Ok(cut(
        &shared(&app).history().preview_text(id).map_err(say)?,
        PREVIEW_TEXT,
    ))
}

#[derive(Serialize)]
struct FileLook {
    kind: &'static str,
    text: Option<String>,
}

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
fn edit_source(app: AppHandle, id: i64) -> Reply<String> {
    shared(&app)
        .history()
        .payload(id)
        .map_err(say)?
        .text
        .ok_or("Only text can be edited.".into())
}

#[tauri::command]
fn paste_clip(app: AppHandle, id: i64, plain: bool) -> Reply {
    paste::paste(&app, id, plain.into())
}

#[tauri::command]
fn copy_clip(app: AppHandle, id: i64, plain: bool) -> Reply {
    paste::copy(&app, id, plain.into())?;
    if !shared(&app).settings().on_top {
        panel::hide(&app);
    }
    windows::toast(&app, "Copied");
    Ok(())
}

#[derive(Serialize)]
struct Safe {
    text: String,
    count: usize,
}

/// Async, so a slow search never blocks the window
#[tauri::command]
async fn safe_text(app: AppHandle, id: i64) -> Reply<Safe> {
    let source = shared(&app).history().safe_source(id).map_err(say)?;
    let (text, count) = source.redact();
    Ok(Safe {
        text: cut(&text, PREVIEW_TEXT),
        count,
    })
}

#[tauri::command]
async fn paste_safe(app: AppHandle, id: i64) -> Reply {
    let source = shared(&app).history().safe_source(id).map_err(say)?;
    let (text, _) = source.redact();
    let (send, receive) = std::sync::mpsc::channel();
    let a = app.clone();
    app.run_on_main_thread(move || {
        let _ = send.send(paste::paste_text(&a, id, text));
    })
    .map_err(say)?;
    receive.recv().map_err(say)?
}

#[tauri::command]
fn copy_image_text(app: AppHandle, id: i64) -> Reply {
    paste::copy_image_text(&app, id)?;
    if !shared(&app).settings().on_top {
        panel::hide(&app);
    }
    windows::toast(&app, "Text copied");
    Ok(())
}

#[tauri::command]
fn toggle_pin(app: AppHandle, id: i64) -> Reply {
    change(&app, |h| h.toggle_pin(id))
}
#[tauri::command]
fn set_title(app: AppHandle, id: i64, title: String) -> Reply {
    change(&app, |h| h.set_title(id, &title))
}
#[tauri::command]
fn edit_text(app: AppHandle, id: i64, text: String) -> Reply {
    change(&app, |h| h.edit_text(id, &text, now()))
}
#[tauri::command]
fn set_list(app: AppHandle, id: i64, list: Option<i64>) -> Reply {
    change(&app, |h| h.set_list(id, list))
}
#[tauri::command]
fn remove_clip(app: AppHandle, id: i64) -> Reply {
    change(&app, |h| h.remove(id, now()))
}
#[tauri::command]
fn restore_clip(app: AppHandle) -> Reply<bool> {
    change(&app, |h| h.restore(now()))
}
#[tauri::command]
fn add_list(app: AppHandle, name: String, color: String, clip: Option<i64>) -> Reply {
    change(&app, |h| {
        let l = h.add_list(&name, &color)?;
        clip.map_or(Ok(()), |c| h.set_list(c, Some(l)))
    })
}
#[tauri::command]
fn remove_list(app: AppHandle, id: i64) -> Reply {
    change(&app, |h| h.remove_list(id))
}

fn change<T>(
    app: &AppHandle,
    f: impl FnOnce(&mut clipekho_core::history::History) -> clipekho_core::Result<T>,
) -> Reply<T> {
    let done = f(&mut shared(app).history()).map_err(say)?;
    clips_changed(app);
    Ok(done)
}

#[tauri::command]
async fn lists(app: AppHandle) -> Vec<List> {
    shared(&app).history().lists().to_vec()
}

#[tauri::command]
async fn would_clear(app: AppHandle, ranges: Vec<Clear>) -> Vec<usize> {
    let s = shared(&app);
    let h = s.history();
    ranges.iter().map(|r| h.would_clear(r)).collect()
}

#[tauri::command]
async fn clear(app: AppHandle, range: Clear) -> Reply {
    let n = change(&app, |h| h.clear(&range))?;
    windows::toast(&app, &format!("Deleted {n} clip{}", if n == 1 { "" } else { "s" }));
    Ok(())
}

#[tauri::command]
async fn would_trim(app: AppHandle, settings: Settings) -> Reply<usize> {
    settings.check().map_err(say)?;
    Ok(shared(&app).history().would_trim(&settings, now()))
}

/// Async, because a privacy change looks at every clip
#[tauri::command]
async fn set_settings(app: AppHandle, settings: serde_json::Map<String, serde_json::Value>) -> Reply<usize> {
    apply(&app, |s| s.with(settings).map_err(say))
}

/// `change` gets the newest settings, so two changes at once both count
fn apply(app: &AppHandle, change: impl FnOnce(&Settings) -> Reply<Settings>) -> Reply<usize> {
    let s = shared(app);
    let _one = s.saving.lock();
    let old = s.settings();
    let mut new = change(&old)?;
    // A window may hold an older copy, from before the user moved the panel
    new.keep_places(&old);
    new.check().map_err(say)?;
    let filter = Filter::new(&new.exclusions, &home(app)).map_err(say)?;
    if new.keys != old.keys
        && let Err(e) = keys::register_all(app, &new.keys)
    {
        let _ = keys::register_all(app, &old.keys);
        return Err(e);
    }
    // Debug builds must not add themselves to the login items
    if new.login != old.login && !cfg!(debug_assertions) {
        #[cfg(target_os = "macos")]
        os::set_login(new.login)?;
        #[cfg(not(target_os = "macos"))]
        {
            let auto = app.autolaunch();
            (if new.login { auto.enable() } else { auto.disable() }).map_err(say)?;
        }
    }
    let trimmed = s
        .change_settings(|s| {
            // The panel may have moved meanwhile
            new.keep_places(s);
            *s = new.clone();
        })
        .map_err(say)?;
    if let Ok(mut f) = s.filter.lock() {
        *f = Arc::new(filter);
    }
    let a = app.clone();
    app.run_on_main_thread(move || applied(&a, &old, &new, trimmed > 0))
        .map_err(say)?;
    Ok(trimmed)
}

/// Shows what changed
fn applied(app: &AppHandle, old: &Settings, new: &Settings, trimmed: bool) {
    if new.hide_from_capture != old.hide_from_capture {
        windows::hide_from_capture(app, new.hide_from_capture);
    }
    if new.theme != old.theme {
        windows::theme(app, new.theme);
    }
    if new.scale != old.scale {
        panel::rescale(app, new.zoom());
        windows::rescale(app, new.zoom());
    }
    log::settings(new);
    let _ = app.emit("settings", new);
    if trimmed
        || new.fuzzy != old.fuzzy
        || (&new.formats, new.secrets, new.secrets_minutes) != (&old.formats, old.secrets, old.secrets_minutes)
    {
        clips_changed(app);
    }
    if (new.tray, new.paused, new.hide_from_capture) != (old.tray, old.paused, old.hide_from_capture) {
        menu::refresh_tray(app);
    }
    if (new.style, new.dense, new.preview, new.open_at, new.scale)
        != (old.style, old.dense, old.preview, old.open_at, old.scale)
    {
        panel::refit(app, new.scale == old.scale);
    }
}

pub fn toggle_pause(app: &AppHandle) {
    let app = app.clone();
    // Saving may wait for another change, which needs the main thread
    std::thread::spawn(move || {
        let failed = apply(&app, |s| {
            Ok(Settings {
                paused: !s.paused,
                ..s.clone()
            })
        })
        .err();
        let paused = shared(&app).settings().paused;
        let text = if paused { "Capture paused" } else { "Capture resumed" };
        windows::toast(&app, failed.as_deref().unwrap_or(text));
    });
}

#[tauri::command]
fn export_settings(app: AppHandle) {
    let bytes = transfer::export(&shared(&app).settings());
    let a = app.clone();
    app.dialog()
        .file()
        .set_file_name("Clipekho settings.json")
        .add_filter("JSON", &["json"])
        .save_file(move |to| {
            let Some(path) = to.and_then(|t| t.into_path().ok()) else {
                return;
            };
            windows::toast(
                &a,
                &match std::fs::write(&path, &bytes) {
                    Ok(()) => "Settings exported".into(),
                    Err(e) => format!("Could not export: {e}"),
                },
            );
        });
}

#[derive(Serialize)]
struct LogState {
    on: bool,
    size: u64,
}
#[tauri::command]
fn log_state() -> LogState {
    log::get().map_or(LogState { on: false, size: 0 }, |l| LogState {
        on: l.on(),
        size: l.size(),
    })
}

#[tauri::command]
fn log_turn(app: AppHandle, on: bool) -> Reply<LogState> {
    let l = log::get().ok_or("The log can't be used right now.")?;
    if !on {
        log::note("log_off", &[]);
    }
    l.turn(on).map_err(say)?;
    if on {
        log::header(&app);
    }
    Ok(log_state())
}

#[tauri::command]
fn log_delete() -> Reply<LogState> {
    if let Some(l) = log::get() {
        l.delete().map_err(say)?;
    }
    Ok(log_state())
}

#[tauri::command]
fn log_save(app: AppHandle) -> Reply {
    let bytes = log::get().and_then(|l| l.read()).ok_or("The log is empty.")?;
    let a = app.clone();
    app.dialog()
        .file()
        .set_file_name("Clipekho log.txt")
        .add_filter("Text", &["txt"])
        .save_file(move |to| {
            let Some(path) = to.and_then(|t| t.into_path().ok()) else {
                return;
            };
            windows::toast(
                &a,
                &match std::fs::write(&path, &bytes) {
                    Ok(()) => "Log saved".into(),
                    Err(e) => format!("Could not save: {e}"),
                },
            );
        });
    Ok(())
}

#[tauri::command]
fn log_failure(app: AppHandle, command: String) {
    log::command_failed(&app, &command);
}
#[tauri::command]
fn log_ui_error(line: u32, column: u32) {
    log::note(
        "ui_error",
        &[("line", u64::from(line).into()), ("column", u64::from(column).into())],
    );
}

#[derive(Serialize)]
struct Imported {
    settings: Settings,
    deletes: usize,
    /// Privacy choices that would protect less
    weaker: Vec<String>,
}

/// Reads and checks a file. The UI asks the user before it applies anything.
#[tauri::command]
async fn read_settings_file(app: AppHandle) -> Reply<Option<Imported>> {
    const MAX: u64 = 1024 * 1024;
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("JSON", &["json"])
        .blocking_pick_file()
        .and_then(|f| f.into_path().ok())
    else {
        return Ok(None);
    };
    if std::fs::metadata(&path).map_err(say)?.len() > MAX {
        return Err("This is not a Clipekho settings file.".into());
    }
    let s = shared(&app);
    let settings = transfer::import(&std::fs::read(&path).map_err(say)?, &s.settings()).map_err(say)?;
    let deletes = s.history().would_trim(&settings, now());
    let weaker = transfer::weaker(&s.settings(), &settings);
    Ok(Some(Imported {
        settings,
        deletes,
        weaker,
    }))
}

/// Global shortcuts would fire while the user records one
#[tauri::command]
fn recording(app: AppHandle, on: bool) -> Reply {
    if on {
        keys::pause(&app);
        Ok(())
    } else {
        keys::register(&app)
    }
}

#[tauri::command]
fn tidy_pattern(pattern: String) -> Reply<String> {
    tidy_glob(&pattern).map_err(say)
}
#[tauri::command]
fn which_pattern(patterns: Vec<String>, name: String) -> Option<String> {
    clipekho_core::rules::first_match(&patterns, &name)
}

#[derive(Serialize)]
struct AppRow {
    id: String,
    name: String,
}
#[tauri::command]
fn fonts() -> Vec<String> {
    os::fonts()
}
#[tauri::command]
fn running_apps() -> Vec<AppRow> {
    os::running_apps()
        .into_iter()
        .map(|a| AppRow { id: a.id, name: a.name })
        .collect()
}

#[tauri::command]
fn show_menu(app: AppHandle, window: WebviewWindow, items: Vec<menu::Item>) -> Reply {
    menu::popup(&app, &window, &items).map_err(say)
}

#[tauri::command]
fn drag(app: AppHandle, window: tauri::WebviewWindow) {
    if window.label() == "settings" {
        let _ = window.start_dragging();
    } else {
        panel::drag(&app);
    }
}
#[tauri::command]
fn resize(app: AppHandle, phase: String, edge: String) {
    panel::resize_by_hand(&app, &phase, &edge);
}
#[tauri::command]
fn hide(app: AppHandle) {
    panel::hide(&app);
}
#[tauri::command]
fn open_settings(app: AppHandle) {
    panel::hide(&app);
    windows::settings(&app);
}
#[tauri::command]
fn open_dialog(app: AppHandle, page: String) {
    windows::dialog(&app, page);
}
#[tauri::command]
fn close_me(window: WebviewWindow) -> Reply {
    window.close().map_err(say)
}
#[tauri::command]
fn allow_paste() -> bool {
    os::can_paste(true)
}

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
    let h = shared(&app)
        .history()
        .payload(id)
        .map_err(say)?
        .text
        .unwrap_or_default();
    let url = h.trim();
    let web = url.get(..8).is_some_and(|s| s.eq_ignore_ascii_case("https://"))
        || url.get(..7).is_some_and(|s| s.eq_ignore_ascii_case("http://"));
    // Other schemes can start apps
    if !web || url.contains(char::is_whitespace) {
        return Err("Only web links can be opened.".into());
    }
    panel::hide(&app);
    app.opener().open_url(url, None::<&str>).map_err(say)
}

#[tauri::command]
fn reveal(app: AppHandle, id: i64) -> Reply {
    // One missing file would make the whole call fail
    let files = existing_files(&app, id)?;
    panel::hide(&app);
    app.opener().reveal_items_in_dir(files).map_err(say)
}

fn existing_files(app: &AppHandle, id: i64) -> Reply<Vec<String>> {
    let files: Vec<_> = shared(app)
        .history()
        .payload(id)
        .map_err(say)?
        .files
        .into_iter()
        .filter(|f| Path::new(f).exists())
        .collect();
    if files.is_empty() {
        Err("This file was moved or deleted.".into())
    } else {
        Ok(files)
    }
}

/// The first file decides which apps are offered
fn choices_for(app: &AppHandle, files: &[String]) -> Choices {
    let picked = shared(app)
        .settings()
        .open_with
        .remove(&type_of(&files[0]))
        .filter(|o| Path::new(&o.path).exists());
    let opener = |(path, name)| Opener { path, name };
    let (default, all) = os::openers(&files[0]);
    choices(default.map(opener), all.into_iter().map(opener).collect(), picked)
}

#[tauri::command]
fn openers(app: AppHandle, id: i64) -> Reply<Choices> {
    Ok(choices_for(&app, &existing_files(&app, id)?))
}

/// A hidden clip with dots for its secrets. A row only has the start of it.
#[tauri::command]
fn masked_text(app: AppHandle, id: i64) -> Reply<String> {
    Ok(shared(&app).history().get(id).map_err(say)?.text.clone())
}

/// `with` is one of the offered apps, or "other" to pick one
#[tauri::command]
fn open_with(app: AppHandle, id: i64, with: String) -> Reply {
    let files = existing_files(&app, id)?;
    if with != "other" {
        // Only an offered app, so the UI can't start just anything
        let opener = choices_for(&app, &files)
            .find(&with)
            .cloned()
            .ok_or("This app is no longer available.")?;
        panel::hide(&app);
        start_app(app, opener, files);
        return Ok(());
    }
    let a = app.clone();
    let (folder, ext) = if cfg!(target_os = "macos") {
        ("/Applications", "app")
    } else {
        ("C:\\Program Files", "exe")
    };
    let (dialog, stay) = panel::attach(&app, app.dialog().file());
    dialog
        .set_directory(folder)
        .add_filter("Apps", &[ext])
        .pick_file(move |f| {
            drop(stay);
            let Some((path, name)) = f
                .and_then(|f| f.into_path().ok())
                .and_then(|p| os::app_file(&p.to_string_lossy()))
            else {
                return;
            };
            panel::hide(&a);
            start_app(a, Opener { path, name }, files);
        });
    Ok(())
}

/// Opens the whole text in the app for text files, or a copied file in its own app. Async, because a big one takes a moment.
#[tauri::command]
async fn open_editor(app: AppHandle, id: i64) -> Reply {
    let (hidden, file) = {
        let s = shared(&app);
        let h = s.history();
        let m = h.get(id).map_err(say)?;
        (m.secret.is_some(), m.kind == Kind::File)
    };
    if hidden {
        return Err("Hidden clips stay in Clipekho.".into());
    }
    let path = if file {
        existing_files(&app, id)?.remove(0)
    } else {
        let text = shared(&app)
            .history()
            .payload(id)
            .map_err(say)?
            .text
            .ok_or("Only text can be opened in an editor.")?;
        editor::write(&editor::folder(&app), id, &text).map_err(say)?
    };
    let choices = choices_for(&app, std::slice::from_ref(&path));
    let opener = choices
        .last
        .or(choices.default)
        .ok_or("No app can open this. Choose one with Open with.")?;
    let a = app.clone();
    app.run_on_main_thread(move || panel::hide(&a)).map_err(say)?;
    os::open_with(&opener.path, &[path])
}

/// Opens the files and remembers the app for this file type
fn start_app(app: AppHandle, opener: Opener, files: Vec<String>) {
    std::thread::spawn(move || {
        if let Err(e) = os::open_with(&opener.path, &files) {
            return windows::toast(&app, &e);
        }
        let _ = shared(&app).change_settings(|s| {
            s.open_with.insert(type_of(&files[0]), opener);
        });
    });
}

#[tauri::command]
fn save_file(app: AppHandle, id: i64) -> Reply {
    let p = shared(&app).history().payload(id).map_err(say)?;
    let (dialog, stay) = panel::attach(&app, app.dialog().file());
    let (dialog, bytes) = match (p.image, p.text) {
        (Some(i), _) => (dialog.set_file_name("Image.png").add_filter("PNG", &["png"]), i),
        // No filter, so the name can end in .md, .json or anything else
        (_, Some(t)) => (dialog.set_file_name(files::new_name(&t)), t.into_bytes()),
        _ => return Err("This clip can't be saved as a file.".into()),
    };
    let a = app.clone();
    dialog.save_file(move |to| {
        drop(stay);
        let Some(path) = to.and_then(|t| t.into_path().ok()) else {
            return;
        };
        panel::hide(&a);
        windows::toast(
            &a,
            &match std::fs::write(&path, &bytes) {
                Ok(()) => "Saved".into(),
                Err(e) => format!("Could not save: {e}"),
            },
        );
    });
    Ok(())
}

/// There is no release server yet, so say so instead of pretending to check
#[tauri::command]
async fn check_updates(app: AppHandle) -> Reply<Option<String>> {
    Ok(update::newer(&app).await?.map(|u| u.version))
}

#[tauri::command]
async fn install_update(app: AppHandle) -> Reply {
    let found = update::newer(&app)
        .await?
        .ok_or("This is already the newest version.")?;
    update::install(&app, found).await?;
    app.restart()
}

/// Also gives the log their names, so it never needs text from the UI
macro_rules! commands {
    ($($name:ident),*) => {
        pub const NAMES: &[&str] = &[$(stringify!($name)),*];
        pub fn all() -> impl Fn(Invoke) -> bool + Send + Sync + 'static { tauri::generate_handler![$($name),*] }
    };
}
commands![
    start,
    query,
    full_text,
    file_look,
    edit_source,
    paste_clip,
    copy_clip,
    safe_text,
    paste_safe,
    copy_image_text,
    toggle_pin,
    set_title,
    edit_text,
    set_list,
    remove_clip,
    restore_clip,
    add_list,
    remove_list,
    lists,
    would_clear,
    clear,
    would_trim,
    set_settings,
    recording,
    tidy_pattern,
    which_pattern,
    masked_text,
    fonts,
    running_apps,
    show_menu,
    drag,
    resize,
    hide,
    open_settings,
    open_dialog,
    close_me,
    allow_paste,
    open_link,
    open_page,
    reveal,
    openers,
    open_with,
    open_editor,
    save_file,
    check_updates,
    install_update,
    export_settings,
    read_settings_file,
    log_state,
    log_turn,
    log_save,
    log_delete,
    log_failure,
    log_ui_error
];
