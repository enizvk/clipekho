use std::sync::atomic::Ordering::Relaxed;

use serde::Deserialize;
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, WebviewWindow};

use crate::state::shared;
use crate::{commands, panel, windows};

const TRAY: &str = "tray";

/// macOS sends copy, paste and undo in text fields through this menu, even though it is never visible
pub fn app_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let edit = Submenu::with_items(app, "Edit", true, &[
        &PredefinedMenuItem::undo(app, None)?, &PredefinedMenuItem::redo(app, None)?, &PredefinedMenuItem::cut(app, None)?,
        &PredefinedMenuItem::copy(app, None)?, &PredefinedMenuItem::paste(app, None)?, &PredefinedMenuItem::select_all(app, None)?,
    ])?;
    let window = Submenu::with_items(app, "Clipekho", true, &[&PredefinedMenuItem::close_window(app, None)?])?;
    Menu::with_items(app, &[&window, &edit])
}

/// A menu described by the UI
#[derive(Deserialize)]
pub struct Item {
    #[serde(default)]
    id: String,
    /// Empty means a line
    #[serde(default)]
    text: String,
    checked: Option<bool>,
    key: Option<String>,
    items: Option<Vec<Item>>,
}

fn build(app: &AppHandle, items: &[Item]) -> tauri::Result<Vec<Box<dyn IsMenuItem<tauri::Wry>>>> {
    items.iter().map(|i| -> tauri::Result<Box<dyn IsMenuItem<tauri::Wry>>> {
        let id = format!("ui:{}", i.id);
        // An odd key only costs the hint, never the item
        let key = i.key.as_deref().filter(|k| !k.is_empty());
        Ok(if i.text.is_empty() { Box::new(PredefinedMenuItem::separator(app)?) }
        else if let Some(sub) = &i.items {
            let inner = build(app, sub)?;
            Box::new(Submenu::with_items(app, &i.text, true, &inner.iter().map(AsRef::as_ref).collect::<Vec<_>>())?)
        } else if let Some(on) = i.checked {
            Box::new(CheckMenuItem::with_id(app, &id, &i.text, true, on, key).or_else(|_| CheckMenuItem::with_id(app, &id, &i.text, true, on, None::<&str>))?)
        } else {
            Box::new(MenuItem::with_id(app, &id, &i.text, true, key).or_else(|_| MenuItem::with_id(app, &id, &i.text, true, None::<&str>))?)
        })
    }).collect()
}

pub fn popup(app: &AppHandle, w: &WebviewWindow, items: &[Item]) -> tauri::Result<()> {
    let inner = build(app, items)?;
    let menu = Menu::with_items(app, &inner.iter().map(AsRef::as_ref).collect::<Vec<_>>())?;
    // The panel must not close while its own menu is open
    let open = &shared(app).menu_open;
    open.store(true, Relaxed);
    let done = w.popup_menu(&menu);
    open.store(false, Relaxed);
    done
}

pub fn clicked(app: &AppHandle, id: &str) {
    match id {
        "tray:open" => panel::show(app),
        "tray:pause" => commands::toggle_pause(app),
        "tray:settings" => windows::settings(app),
        "tray:updates" => windows::settings_at(app, "check"),
        "tray:about" => windows::settings_at(app, "About"),
        "tray:quit" => app.exit(0),
        id => if let Some(id) = id.strip_prefix("ui:") { let _ = app.emit_to(panel::LABEL, "menu", id); },
    }
}

fn tray_menu(app: &AppHandle, paused: bool) -> tauri::Result<Menu<tauri::Wry>> {
    Menu::with_items(app, &[
        &MenuItem::with_id(app, "tray:open", "Open", true, None::<&str>)?,
        &CheckMenuItem::with_id(app, "tray:pause", "Pause capture", true, paused, None::<&str>)?,
        &MenuItem::with_id(app, "tray:settings", "Settings…", true, None::<&str>)?,
        &PredefinedMenuItem::separator(app)?,
        &MenuItem::with_id(app, "tray:updates", "Check for Updates…", true, None::<&str>)?,
        &MenuItem::with_id(app, "tray:about", "About Clipekho", true, None::<&str>)?,
        &MenuItem::with_id(app, "tray:quit", "Quit Clipekho", true, None::<&str>)?,
    ])
}

fn icon(paused: bool) -> tauri::Result<tauri::image::Image<'static>> {
    #[cfg(target_os = "macos")]
    const ICONS: [&[u8]; 2] = [include_bytes!("../icons/tray.png"), include_bytes!("../icons/tray-paused.png")];
    // Windows does not recolor tray icons, and black would vanish on a dark taskbar
    #[cfg(not(target_os = "macos"))]
    const ICONS: [&[u8]; 2] = [include_bytes!("../icons/tray-windows.png"), include_bytes!("../icons/tray-windows-paused.png")];
    tauri::image::Image::from_bytes(ICONS[usize::from(paused)])
}

pub fn tray(app: &AppHandle) -> tauri::Result<()> {
    let s = shared(app).settings();
    let t = TrayIconBuilder::with_id(TRAY).tooltip("Clipekho").icon_templated(icon(s.paused)?)
        .menu(&tray_menu(app, s.paused)?).show_menu_on_left_click(false)
        .on_tray_icon_event(|t, e| if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e { panel::toggle(t.app_handle()) })
        .build(app)?;
    t.set_visible(s.tray)
}

pub fn show_tray(app: &AppHandle, on: bool) { if let Some(t) = app.tray_by_id(TRAY) { let _ = t.set_visible(on); } }

pub fn refresh_tray(app: &AppHandle) {
    let s = shared(app).settings();
    let Some(t) = app.tray_by_id(TRAY) else { return };
    if let Ok(i) = icon(s.paused) { let _ = t.set_icon_templated(Some(i)); }
    if let Ok(m) = tray_menu(app, s.paused) { let _ = t.set_menu(Some(m)); }
    let _ = t.set_visible(s.tray);
}
