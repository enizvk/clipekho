use std::sync::atomic::Ordering::Relaxed;

use serde::Deserialize;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, IconMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, WebviewWindow};

use crate::sharing::{self, Look};
use crate::state::shared;
use crate::{commands, panel, windows};

const TRAY: &str = "tray";

/// macOS sends copy, paste and undo in text fields through this menu, even though it is never visible
pub fn app_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;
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
    icon: Option<String>,
    checked: Option<bool>,
    key: Option<String>,
    items: Option<Vec<Item>>,
}

/// Made by scripts/menu-icons.swift from src/icons.svg
fn picture(name: &str) -> Option<Image<'static>> {
    macro_rules! find { ($($n:literal)*) => { match name { $($n => &include_bytes!(concat!("../icons/menu/", $n, ".png"))[..],)* _ => return None } } }
    let i = Image::from_bytes(find!("clip" "text" "lock" "copy" "image" "globe" "open" "folder" "tag" "pencil" "save" "pin" "list" "block" "trash")).ok()?;
    if cfg!(target_os = "macos") {
        return Some(i);
    }
    // Windows shows icons as they are, and only gray can be seen on both a light and a dark menu
    let (mut pixels, w, h) = (i.rgba().to_vec(), i.width(), i.height());
    for p in pixels.as_chunks_mut::<4>().0 {
        p[..3].fill(128);
    }
    Some(Image::new_owned(pixels, w, h))
}

fn build(app: &AppHandle, items: &[Item]) -> tauri::Result<Vec<Box<dyn IsMenuItem<tauri::Wry>>>> {
    items
        .iter()
        .map(|i| -> tauri::Result<Box<dyn IsMenuItem<tauri::Wry>>> {
            let id = format!("ui:{}", i.id);
            // An odd key only costs the hint, never the item
            let key = i.key.as_deref().filter(|k| !k.is_empty());
            let icon = i.icon.as_deref().and_then(picture);
            Ok(if i.text.is_empty() {
                Box::new(PredefinedMenuItem::separator(app)?)
            } else if let Some(sub) = &i.items {
                let inner = build(app, sub)?;
                let sub =
                    Submenu::with_items(app, &i.text, true, &inner.iter().map(AsRef::as_ref).collect::<Vec<_>>())?;
                if icon.is_some() {
                    sub.set_icon_templated(icon)?;
                }
                Box::new(sub)
            } else if let Some(on) = i.checked {
                Box::new(
                    CheckMenuItem::with_id(app, &id, &i.text, true, on, key)
                        .or_else(|_| CheckMenuItem::with_id(app, &id, &i.text, true, on, None::<&str>))?,
                )
            } else if icon.is_some() {
                let item = IconMenuItem::with_id(app, &id, &i.text, true, None, key)
                    .or_else(|_| IconMenuItem::with_id(app, &id, &i.text, true, None, None::<&str>))?;
                item.set_icon_templated(icon)?;
                Box::new(item)
            } else {
                Box::new(
                    MenuItem::with_id(app, &id, &i.text, true, key)
                        .or_else(|_| MenuItem::with_id(app, &id, &i.text, true, None::<&str>))?,
                )
            })
        })
        .collect()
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
        id => {
            if let Some(id) = id.strip_prefix("ui:") {
                let _ = app.emit_to(panel::LABEL, "menu", id);
            }
        }
    }
}

fn tray_menu(app: &AppHandle, paused: bool) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "tray:open", "Open", true, None::<&str>)?,
            &CheckMenuItem::with_id(app, "tray:pause", "Pause capture", true, paused, None::<&str>)?,
            &MenuItem::with_id(app, "tray:settings", "Settings…", true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "tray:updates", "Check for Updates…", true, None::<&str>)?,
            &MenuItem::with_id(app, "tray:about", "About Clipekho", true, None::<&str>)?,
            &MenuItem::with_id(app, "tray:quit", "Quit Clipekho", true, None::<&str>)?,
        ],
    )?;
    let note = match sharing::now(app) {
        Look::Normal => return Ok(menu),
        Look::Hidden => "Hidden from screen sharing",
        Look::Exposed => "Visible in screen sharing",
    };
    menu.prepend_items(&[
        &MenuItem::new(app, note, false, None::<&str>)?,
        &PredefinedMenuItem::separator(app)?,
    ])?;
    Ok(menu)
}

fn icon(paused: bool) -> tauri::Result<Image<'static>> {
    #[cfg(target_os = "macos")]
    const ICONS: [&[u8]; 2] = [
        include_bytes!("../icons/tray.png"),
        include_bytes!("../icons/tray-paused.png"),
    ];
    // Windows does not recolor tray icons, and black would vanish on a dark taskbar
    #[cfg(not(target_os = "macos"))]
    const ICONS: [&[u8]; 2] = [
        include_bytes!("../icons/tray-windows.png"),
        include_bytes!("../icons/tray-windows-paused.png"),
    ];
    Image::from_bytes(ICONS[usize::from(paused)])
}

pub fn tray(app: &AppHandle) -> tauri::Result<()> {
    let s = shared(app).settings();
    let t = TrayIconBuilder::with_id(TRAY)
        .tooltip("Clipekho")
        .icon_templated(icon(s.paused)?)
        .menu(&tray_menu(app, s.paused)?)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|t, e| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                panel::toggle(t.app_handle())
            }
        })
        .build(app)?;
    t.set_visible(s.tray)
}

pub fn show_tray(app: &AppHandle, on: bool) {
    if let Some(t) = app.tray_by_id(TRAY) {
        let _ = t.set_visible(on);
    }
}

/// `crossed` is how much of the line through a hidden icon is drawn, from 0 to 1
pub fn draw_tray(app: &AppHandle, crossed: f32) {
    let (Some(t), Ok(i)) = (app.tray_by_id(TRAY), icon(shared(app).settings().paused)) else {
        return;
    };
    let (mut pixels, w, h) = (i.rgba().to_vec(), i.width(), i.height());
    let _ = match sharing::now(app) {
        Look::Normal => t.set_icon_templated(Some(i)),
        Look::Hidden => {
            sharing::cross_out(&mut pixels, w as usize, crossed);
            t.set_icon_templated(Some(Image::new_owned(pixels, w, h)))
        }
        // A template icon can't have a color
        Look::Exposed => {
            sharing::redden(&mut pixels);
            t.set_icon(Some(Image::new_owned(pixels, w, h)))
        }
    };
}

pub fn refresh_tray(app: &AppHandle) {
    let s = shared(app).settings();
    let Some(t) = app.tray_by_id(TRAY) else { return };
    draw_tray(app, 1.0);
    if let Ok(m) = tray_menu(app, s.paused) {
        let _ = t.set_menu(Some(m));
    }
    let _ = t.set_visible(s.tray);
}
