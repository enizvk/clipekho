use std::collections::BTreeMap;

use tauri::AppHandle;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::state::shared;
use crate::{commands, panel, paste};

/// Actions that work from any app
const GLOBAL: [&str; 4] = ["open", "plainLast", "pause", "empty"];

fn parse(combo: &str) -> Option<Shortcut> {
    let mut mods = Modifiers::empty();
    let mut code = None;
    for p in combo.split('+') {
        match p {
            "mod" => {
                mods |= if cfg!(target_os = "macos") {
                    Modifiers::SUPER
                } else {
                    Modifiers::CONTROL
                }
            }
            "ctrl" => mods |= Modifiers::CONTROL,
            "alt" => mods |= Modifiers::ALT,
            "shift" => mods |= Modifiers::SHIFT,
            key => code = Some(key_code(key)?),
        }
    }
    Some(Shortcut::new(Some(mods), code?))
}

fn key_code(k: &str) -> Option<Code> {
    let name = match k {
        "[" => "BracketLeft".into(),
        "]" => "BracketRight".into(),
        "," => "Comma".into(),
        "." => "Period".into(),
        "/" => "Slash".into(),
        "\\" => "Backslash".into(),
        ";" => "Semicolon".into(),
        "'" => "Quote".into(),
        "`" => "Backquote".into(),
        "-" => "Minus".into(),
        "=" => "Equal".into(),
        "backspace" => "Backspace".into(),
        "enter" => "Enter".into(),
        " " => "Space".into(),
        "tab" => "Tab".into(),
        "arrowup" => "ArrowUp".into(),
        "arrowdown" => "ArrowDown".into(),
        "arrowleft" => "ArrowLeft".into(),
        "arrowright" => "ArrowRight".into(),
        k if k.len() == 1 && k.as_bytes()[0].is_ascii_digit() => format!("Digit{k}"),
        k if k.len() == 1 && k.as_bytes()[0].is_ascii_alphabetic() => format!("Key{}", k.to_uppercase()),
        k if k.starts_with('f') => k.to_uppercase(),
        _ => return None,
    };
    name.parse().ok()
}

fn run(app: &AppHandle, action: &str) {
    match action {
        "open" => panel::toggle(app),
        "plainLast" => paste::newest_plain(app),
        "pause" => commands::toggle_pause(app),
        "empty" => paste::empty(app),
        _ => {}
    }
}

pub fn pause(app: &AppHandle) {
    let _ = app.global_shortcut().unregister_all();
}

pub fn register(app: &AppHandle) -> Result<(), String> {
    register_all(app, &shared(app).settings().keys)
}

/// Replaces all global shortcuts. On failure the caller decides what to put back.
pub fn register_all(app: &AppHandle, keys: &BTreeMap<String, String>) -> Result<(), String> {
    pause(app);
    for action in GLOBAL {
        let Some(combo) = keys.get(action).filter(|c| !c.is_empty()) else {
            continue;
        };
        let taken = || format!("The shortcut for \"{action}\" can't be used. Another app may own it.");
        let shortcut = parse(combo).ok_or_else(taken)?;
        app.global_shortcut()
            .on_shortcut(shortcut, move |app, _, e| {
                if e.state() == ShortcutState::Pressed {
                    run(app, action)
                }
            })
            .map_err(|_| taken())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combos_become_shortcuts() {
        for c in [
            "mod+shift+v",
            "alt+f5",
            "mod+[",
            "f8",
            "ctrl+alt+backspace",
            "mod+arrowup",
            "mod+0",
        ] {
            assert!(parse(c).is_some(), "{c}");
        }
        for c in ["", "mod", "mod+é", "mod+fancy"] {
            assert!(parse(c).is_none(), "{c}");
        }
    }
}
