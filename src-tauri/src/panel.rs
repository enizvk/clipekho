use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use clipekho_core::place::{Rect, between, min_size, panel_size, place, remember_size, resize};
use clipekho_core::settings::{OnOpen, OpenAt, Settings, Style};
use clipekho_platform as os;
use tauri::utils::config::WindowEffectsConfig;
use tauri::window::{Effect, EffectState};
use tauri::{AppHandle, Emitter, Manager, Monitor, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_dialog::FileDialogBuilder;

use crate::state::shared;

pub const LABEL: &str = "shelf";
const RADIUS: f64 = 20.0;

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let zoom = shared(app).settings().zoom();
    let mut b = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("Clipekho")
        .decorations(false)
        .transparent(true)
        .resizable(false)
        .maximizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .accept_first_mouse(true)
        .visible(false)
        .focused(false)
        // The Windows shadow has its own corners, which would show around a see-through panel
        .shadow(!cfg!(windows))
        .inner_size(520.0, 442.0)
        .content_protected(shared(app).settings().hide_from_capture);
    if let Some(e) = effects(cfg!(windows), zoom) {
        b = b.effects(e);
    }
    b.build()?.set_zoom(zoom)
}

/// Windows gets none: its Acrylic blur failed in the dark theme. The page's opacity is enough there.
fn effects(windows: bool, zoom: f64) -> Option<WindowEffectsConfig> {
    (!windows).then(|| WindowEffectsConfig {
        effects: vec![Effect::HudWindow],
        state: Some(EffectState::Active),
        radius: Some(RADIUS * zoom),
        ..Default::default()
    })
}

pub fn rescale(app: &AppHandle, zoom: f64) {
    let Some(w) = window(app) else { return };
    let _ = w.set_zoom(zoom);
    if let Some(e) = effects(cfg!(windows), zoom) {
        let _ = w.set_effects(e);
    }
}

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(LABEL)
}
pub fn is_open(app: &AppHandle) -> bool {
    window(app).is_some_and(|w| w.is_visible().unwrap_or(false))
}

fn area(m: &Monitor) -> Rect {
    let (a, k) = (m.work_area(), m.scale_factor());
    Rect {
        x: f64::from(a.position.x) / k,
        y: f64::from(a.position.y) / k,
        w: f64::from(a.size.width) / k,
        h: f64::from(a.size.height) / k,
    }
}

/// The screen that holds this point, and the point in that screen's units.
/// macOS scales every point by the main screen, Windows uses real pixels everywhere.
fn screen_at(app: &AppHandle, p: PhysicalPosition<f64>) -> Option<(Monitor, (f64, f64))> {
    let main = app.primary_monitor().ok()??;
    let all = app.available_monitors().ok()?;
    let local = |m: &Monitor| {
        let k = if cfg!(target_os = "macos") {
            main.scale_factor()
        } else {
            m.scale_factor()
        };
        (p.x / k, p.y / k)
    };
    let holds = |m: &Monitor| {
        let (k, (x, y)) = (m.scale_factor(), local(m));
        let (l, t) = (f64::from(m.position().x) / k, f64::from(m.position().y) / k);
        x >= l && y >= t && x < l + f64::from(m.size().width) / k && y < t + f64::from(m.size().height) / k
    };
    let m = all.into_iter().find(holds).unwrap_or(main.clone());
    let point = local(&m);
    Some((m, point))
}

fn arrange(app: &AppHandle, s: &Settings, open_at: OpenAt, last: Option<(f64, f64)>, smooth: bool) {
    let Some(w) = window(app) else { return };
    let Some((mut screen, cursor)) = app.cursor_position().ok().and_then(|c| screen_at(app, c)) else {
        return;
    };
    if open_at == OpenAt::Last
        && let Some((x, y)) = last
    {
        let inside = |m: &Monitor| {
            let a = area(m);
            x >= a.x - a.w && x < a.x + a.w && y >= a.y && y < a.y + a.h && x + 40.0 >= a.x
        };
        if let Some(m) = app
            .available_monitors()
            .ok()
            .and_then(|all| all.into_iter().find(inside))
        {
            screen = m;
        }
    }
    let a = area(&screen);
    let size = panel_size(s, a);
    let (x, y) = place(open_at, a, size, cursor, last);
    shared(app).dragging.store(false, Relaxed);
    let to = Rect {
        x,
        y,
        w: size.0,
        h: size.1,
    };
    if smooth {
        glide(app, &w, screen, to)
    } else {
        stop(app);
        put(&w, &screen, to)
    }
}

fn last(s: &Settings) -> Option<(f64, f64)> {
    if s.style == Style::List {
        s.last_list
    } else {
        s.last_cards
    }
}

fn position(w: &WebviewWindow) -> Option<(f64, f64)> {
    let (p, k) = (w.outer_position().ok()?, w.scale_factor().ok()?);
    Some((f64::from(p.x) / k, f64::from(p.y) / k))
}

/// After a style, size or preview change
pub fn refit(app: &AppHandle, smooth: bool) {
    let s = shared(app).settings();
    if !is_open(app) {
        return;
    }
    match s.open_at {
        // These spots are the user's, so stay there
        OpenAt::Cursor | OpenAt::Last => {
            // Mid glide, the spot that counts is where it is going
            let going = shared(app).glide.lock().ok().and_then(|g| g.to).map(|r| (r.x, r.y));
            arrange(
                app,
                &s,
                OpenAt::Last,
                going.or_else(|| window(app).and_then(|w| position(&w))),
                smooth,
            );
        }
        at => arrange(app, &s, at, None, smooth),
    }
}

pub fn toggle(app: &AppHandle) {
    // Kept on top but not focused: the shortcut brings the focus back instead of closing
    let focused = window(app).is_some_and(|w| w.is_focused().unwrap_or(false));
    if is_open(app) && focused { hide(app) } else { show(app) }
}

pub fn show(app: &AppHandle) {
    let st = shared(app);
    let s = st.settings();
    remember_target(app);
    let Some(w) = window(app) else { return };
    if !is_open(app) {
        let fresh = st.has_new.swap(false, Relaxed);
        arrange(app, &s, s.open_at, last(&s), false);
        let reset = s.on_open == OnOpen::Always || (s.on_open == OnOpen::New && fresh);
        let _ = w.emit("open", serde_json::json!({ "reset": reset, "accent": os::accent() }));
        let shown = w.show().is_ok();
        crate::log::note("panel_opened", &[("ok", shown.into())]);
    }
    let _ = w.set_focus();
}

/// The panel is about to take the focus, so note who had it
fn remember_target(app: &AppHandle) {
    let me = std::process::id() as isize;
    if let Some(a) = os::front_app().filter(|a| a.target != me && !a.name.eq_ignore_ascii_case("clipekho"))
        && let Ok(mut t) = shared(app).target.lock()
    {
        *t = Some(a);
    }
}

pub fn hide(app: &AppHandle) {
    if let Some(w) = window(app) {
        let _ = w.hide();
    }
}

/// Keeps the panel open until this is dropped
pub struct Stay(AppHandle);
impl Drop for Stay {
    fn drop(&mut self) {
        shared(&self.0).menu_open.store(false, Relaxed);
    }
}

/// A file window opens on top of the panel. It would be invisible if the panel was hidden first.
pub fn attach(app: &AppHandle, dialog: FileDialogBuilder<tauri::Wry>) -> (FileDialogBuilder<tauri::Wry>, Stay) {
    shared(app).menu_open.store(true, Relaxed);
    (
        match window(app) {
            Some(w) => dialog.set_parent(&w),
            None => dialog,
        },
        Stay(app.clone()),
    )
}

pub fn blurred(app: &AppHandle) {
    let s = shared(app);
    if !s.settings().on_top && !s.menu_open.load(Relaxed) {
        hide(app);
    }
}

pub fn drag(app: &AppHandle) {
    stop(app);
    shared(app).dragging.store(true, Relaxed);
    if let Some(w) = window(app) {
        let _ = w.start_dragging();
    }
}

/// One drag of a side or corner. Everything is measured from its start.
pub struct Grip {
    edge: String,
    cursor: (f64, f64),
    rect: Rect,
    screen: Monitor,
}

/// The page only says when the mouse moves. The position comes from the OS, so zoom can't skew it.
pub fn resize_by_hand(app: &AppHandle, phase: &str, edge: &str) {
    let st = shared(app);
    let Some(w) = window(app) else { return };
    let Some((screen, cursor)) = app.cursor_position().ok().and_then(|c| screen_at(app, c)) else {
        return;
    };
    let s = st.settings();
    let Ok(mut grip) = st.resizing.lock() else { return };
    if phase == "start" {
        stop(app);
        let Some(rect) = frame(&w) else { return };
        // Cards have a fixed height
        let edge = edge
            .chars()
            .filter(|c| s.style == Style::List || "ew".contains(*c))
            .collect();
        *grip = Some(Grip {
            edge,
            cursor,
            rect,
            screen,
        });
        return;
    }
    let Some(g) = grip.as_ref() else { return };
    let r = resize(
        g.rect,
        &g.edge,
        (cursor.0 - g.cursor.0, cursor.1 - g.cursor.1),
        min_size(&s),
        area(&g.screen),
    );
    put(&w, &g.screen, r);
    if phase != "end" {
        return;
    }
    *grip = None;
    drop(grip);
    let _ = st.change_settings(|s| {
        remember_size(s, (r.w.round(), r.h.round()));
        if s.style == Style::List {
            s.last_list = Some((r.x, r.y))
        } else {
            s.last_cards = Some((r.x, r.y))
        }
    });
}

/// Where the panel is gliding to. The number goes up with each move, so older ones stop.
#[derive(Default)]
pub struct Glide {
    turn: u64,
    to: Option<Rect>,
}

/// Same length and curve as the preview in app.css
const GLIDE: Duration = Duration::from_millis(240);
const FRAME: Duration = Duration::from_millis(7);

fn stop(app: &AppHandle) {
    if let Ok(mut g) = shared(app).glide.lock() {
        g.turn += 1;
        g.to = None;
    }
}

fn glide(app: &AppHandle, w: &WebviewWindow, screen: Monitor, to: Rect) {
    let Some(from) = frame(w).filter(|f| *f != to && !os::less_motion()) else {
        stop(app);
        return put(w, &screen, to);
    };
    let me = {
        let st = shared(app);
        let Ok(mut g) = st.glide.lock() else { return };
        g.turn += 1;
        g.to = Some(to);
        g.turn
    };
    let (app, w) = (app.clone(), w.clone());
    thread::spawn(move || {
        let start = Instant::now();
        loop {
            // One frame at a time: a busy main thread skips frames, and never gets a queue of them
            let (done, wait) = mpsc::channel();
            let (a, win, screen) = (app.clone(), w.clone(), screen.clone());
            let sent = app.run_on_main_thread(move || {
                let t = start.elapsed().as_secs_f64() / GLIDE.as_secs_f64();
                let st = shared(&a);
                let Ok(mut g) = st.glide.lock() else { return };
                if g.turn != me {
                    return;
                }
                if t >= 1.0 {
                    g.to = None;
                }
                drop(g);
                put(&win, &screen, between(from, to, t));
                let _ = done.send(t < 1.0);
            });
            if sent.is_err() || !wait.recv().unwrap_or(false) {
                return;
            }
            thread::sleep(FRAME);
        }
    });
}

fn frame(w: &WebviewWindow) -> Option<Rect> {
    let ((x, y), size, k) = (position(w)?, w.inner_size().ok()?, w.scale_factor().ok()?);
    Some(Rect {
        x,
        y,
        w: f64::from(size.width) / k,
        h: f64::from(size.height) / k,
    })
}

fn put(w: &WebviewWindow, screen: &Monitor, r: Rect) {
    let k = if cfg!(target_os = "macos") {
        1.0
    } else {
        screen.scale_factor()
    };
    let win = w.clone();
    let _ = w.run_on_main_thread(move || {
        #[cfg(target_os = "macos")]
        let handle = win.ns_window();
        #[cfg(windows)]
        let handle = win.hwnd().map(|h| h.0);
        if let Ok(h) = handle {
            os::set_frame(h, r.x * k, r.y * k, r.w * k, r.h * k);
        }
    });
}

pub fn moved(app: &AppHandle) {
    let st = shared(app);
    if !st.dragging.load(Relaxed) {
        return;
    }
    let Some(p) = window(app).and_then(|w| position(&w)) else {
        return;
    };
    let _ = st.change_settings(|s| {
        if s.style == Style::List {
            s.last_list = Some(p)
        } else {
            s.last_cards = Some(p)
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_macos_gets_a_blur_effect() {
        assert!(effects(false, 1.0).is_some());
        assert!(effects(true, 1.0).is_none());
    }
}
