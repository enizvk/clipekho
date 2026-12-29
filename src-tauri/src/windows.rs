use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::thread;
use std::time::Duration;

use crate::state::{Shared, shared};
use clipekho_core::settings::Theme;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

/// Native blur and title bars follow this too
pub fn theme(app: &AppHandle, t: Theme) {
    app.set_theme(match t {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    });
}

/// For the windows that are open already. New ones ask for this when they are made.
pub fn hide_from_capture(app: &AppHandle, on: bool) {
    for w in app.webview_windows().values() {
        let _ = w.set_content_protected(on);
    }
}

/// Opens a normal window, or brings it to the front
fn open(app: &AppHandle, label: &str, page: &str, title: &str, size: (f64, f64)) {
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.set_focus();
        return;
    }
    let zoom = shared(app).settings().zoom();
    let (w, h) = fit(app, size, zoom);
    // The small dialogs have nothing to gain from more room
    let resizable = label == "settings" || page.starts_with("edit");
    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App(format!("index.html#{page}").into()))
        .title(title)
        .inner_size(w, h)
        .resizable(resizable)
        .min_inner_size((SMALLEST.0 * zoom).min(w), (SMALLEST.1 * zoom).min(h))
        .maximizable(false)
        .minimizable(false)
        .always_on_top(label == "dialog")
        .center()
        .content_protected(shared(app).settings().hide_from_capture);
    // A Mac title bar can't show an icon, so the settings page draws its own
    #[cfg(target_os = "macos")]
    let builder = if label == "settings" {
        builder
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true)
    } else {
        builder
    };
    match builder.build() {
        Ok(w) => {
            let _ = w.set_zoom(zoom);
        }
        Err(e) => eprintln!("could not open {label}: {e}"),
    }
}

/// Zoomed, but never bigger than the screen. The page scrolls instead.
fn fit(app: &AppHandle, (w, h): (f64, f64), zoom: f64) -> (f64, f64) {
    const TITLE_BAR: f64 = 40.0;
    let Ok(Some(m)) = app.primary_monitor() else {
        return (w * zoom, h * zoom);
    };
    let (r, k) = (m.work_area().size, m.scale_factor());
    (
        (w * zoom).min(f64::from(r.width) / k),
        (h * zoom).min(f64::from(r.height) / k - TITLE_BAR),
    )
}

const SMALLEST: (f64, f64) = (520.0, 360.0);
const SETTINGS: (f64, f64) = (720.0, 560.0);

/// The settings window is the only one that can be open while the size changes
pub fn rescale(app: &AppHandle, zoom: f64) {
    let Some(w) = app.get_webview_window("settings") else {
        return;
    };
    let size = fit(app, SETTINGS, zoom);
    let _ = (w.set_zoom(zoom), w.set_size(tauri::LogicalSize::new(size.0, size.1)));
}

/// Windows need the main thread, and creating one inside a command can deadlock on Windows
fn later(app: &AppHandle, f: impl FnOnce(&AppHandle) + Send + 'static) {
    let a = app.clone();
    thread::spawn(move || {
        let b = a.clone();
        let _ = a.run_on_main_thread(move || f(&b));
    });
}

pub fn settings(app: &AppHandle) {
    // Without a history there is only the error message
    if app.try_state::<Shared>().is_none() {
        return;
    }
    later(app, |a| open(a, "settings", "settings", "Clipekho Settings", SETTINGS));
}

/// Settings, on a given page. "check" is the Updates page, checking right away.
pub fn settings_at(app: &AppHandle, page: &'static str) {
    if app.try_state::<Shared>().is_none() {
        return;
    }
    later(app, move |a| {
        if a.get_webview_window("settings").is_some() {
            let _ = a.emit_to("settings", "settings-page", page);
        }
        open(
            a,
            "settings",
            &format!("settings/{page}"),
            "Clipekho Settings",
            SETTINGS,
        );
    });
}

pub fn dialog(app: &AppHandle, page: String) {
    later(app, move |a| {
        if let Some(w) = a.get_webview_window("dialog") {
            let _ = w.destroy();
        }
        let (title, size) = match page.split('/').next() {
            Some("title") => ("Clip title", (380.0, 150.0)),
            Some("edit") => ("Edit text", (560.0, 420.0)),
            Some("list") => ("New list", (380.0, 190.0)),
            _ => ("Clear clipboard history", (380.0, 400.0)),
        };
        open(a, "dialog", &page, title, size);
    });
}

/// A short message near the top of the screen. It never takes the focus.
pub fn toast(app: &AppHandle, text: &str) {
    static LATEST: AtomicU64 = AtomicU64::new(0);
    let me = LATEST.fetch_add(1, Relaxed) + 1;
    let text = text.to_string();
    later(app, move |a| {
        let page = format!(
            "index.html#toast/{}",
            text.bytes().map(|b| format!("{b:02x}")).collect::<String>()
        );
        if a.get_webview_window("toast").is_some() {
            let _ = a.emit_to("toast", "toast", &text);
        } else if let Ok(w) = WebviewWindowBuilder::new(a, "toast", WebviewUrl::App(page.into()))
            .title("Clipekho")
            .inner_size(460.0, 60.0)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .resizable(false)
            .skip_taskbar(true)
            .always_on_top(true)
            .visible_on_all_workspaces(true)
            .focused(false)
            .focusable(false)
            .content_protected(shared(a).settings().hide_from_capture)
            .build()
        {
            let _ = w.set_ignore_cursor_events(true);
            if let Ok(Some(m)) = w.primary_monitor() {
                let (r, k) = (m.work_area(), m.scale_factor());
                let x = f64::from(r.position.x) / k + (f64::from(r.size.width) / k - 460.0) / 2.0;
                let _ = w.set_position(tauri::LogicalPosition::new(x, f64::from(r.position.y) / k + 12.0));
            }
        }
        let a = a.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(2600));
            if LATEST.load(Relaxed) == me
                && let Some(w) = a.get_webview_window("toast")
            {
                let _ = w.destroy();
            }
        });
    });
}
