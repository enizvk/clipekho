use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use clipekho_core::images::to_bmp;
use clipekho_platform::{self as os, Content};
use tauri::AppHandle;

use crate::state::{board, clips_changed, now, shared};
use crate::{log, panel, windows};

#[derive(Clone, Copy, PartialEq)]
pub enum Form {
    Original,
    Plain,
}
impl From<bool> for Form {
    fn from(plain: bool) -> Self {
        if plain { Self::Plain } else { Self::Original }
    }
}

fn put(app: &AppHandle, id: i64, c: &Content) -> Result<(), String> {
    let s = shared(app);
    s.own.store(board().write(c), Relaxed);
    s.history().touch(id, now()).map_err(|e| e.to_string())?;
    clips_changed(app);
    Ok(())
}

pub fn copy_image_text(app: &AppHandle, id: i64) -> Result<(), String> {
    let text = shared(app)
        .history()
        .get(id)
        .map_err(|e| e.to_string())?
        .image_text
        .clone()
        .filter(|t| !t.is_empty());
    put(
        app,
        id,
        &Content {
            text: Some(text.ok_or("No text was found in this image.")?),
            ..Default::default()
        },
    )
}

/// Puts a clip on the clipboard and marks it as used.
pub fn copy(app: &AppHandle, id: i64, form: Form) -> Result<(), String> {
    let s = shared(app);
    let (p, private) = {
        let h = s.history();
        (
            h.payload(id).map_err(|e| e.to_string())?,
            h.get(id).map_err(|e| e.to_string())?.secret.is_some(),
        )
    };
    if let Some(f) = p.files.iter().find(|f| !std::path::Path::new(f).exists()) {
        return Err(format!("This file no longer exists: {f}"));
    }
    let mut c = Content {
        text: p.text,
        html: p.html,
        rtf: p.rtf,
        image: p.image,
        bmp: None,
        files: p.files,
        private,
        source: None,
    };
    if form == Form::Plain {
        (c.html, c.rtf) = (None, None);
    }
    if cfg!(windows) {
        c.bmp = c.image.as_deref().and_then(to_bmp);
    }
    put(app, id, &c)
}

pub fn paste(app: &AppHandle, id: i64, form: Form) -> Result<(), String> {
    copy(app, id, form)?;
    send(app)
}

/// Pastes a text made from a clip, such as one without its secrets
pub fn paste_text(app: &AppHandle, id: i64, text: String) -> Result<(), String> {
    put(
        app,
        id,
        &Content {
            text: Some(text),
            ..Default::default()
        },
    )?;
    send(app)
}

fn send(app: &AppHandle) -> Result<(), String> {
    let s = shared(app);
    let settings = s.settings();
    let target = s.target.lock().ok().and_then(|t| t.clone());
    if !settings.on_top {
        panel::hide(app);
    }
    let has_target = target.is_some();
    let Some(target) = target.filter(|_| settings.direct) else {
        log::note(
            "paste",
            &[("result", "copied_only".into()), ("has_target", has_target.into())],
        );
        windows::toast(app, "Copied");
        return Ok(());
    };
    if !os::can_paste(false) {
        log::note("paste", &[("result", "no_access".into())]);
        os::can_paste(true);
        windows::toast(app, "Copied. Allow Accessibility access to paste directly.");
        return Ok(());
    }
    os::activate(&target);
    let app = app.clone();
    thread::spawn(move || {
        // Press only when the right app has the focus, or the clip could land somewhere else
        for _ in 0..40 {
            if front(&app).is_some_and(|a| a.target == target.target) {
                thread::sleep(Duration::from_millis(30));
                os::press_paste();
                return log::note("paste", &[("result", "sent".into())]);
            }
            thread::sleep(Duration::from_millis(15));
        }
        log::note("paste", &[("result", "no_focus".into())]);
        windows::toast(&app, "Copied. The other app did not come to the front.");
    });
    Ok(())
}

fn front(app: &AppHandle) -> Option<os::App> {
    let (send, receive) = channel();
    app.run_on_main_thread(move || {
        let _ = send.send(os::front_app());
    })
    .ok()?;
    receive.recv_timeout(Duration::from_millis(500)).ok()?
}

pub fn newest_plain(app: &AppHandle) {
    let id = shared(app).history().newest().map(|m| m.id);
    let Some(id) = id else {
        return windows::toast(app, "Nothing to paste yet");
    };
    if let Err(e) = copy(app, id, Form::Plain) {
        return windows::toast(app, &e);
    }
    if !os::can_paste(false) {
        os::can_paste(true);
        return windows::toast(app, "Copied. Allow Accessibility access to paste directly.");
    }
    // The shortcut's own keys are still down for a moment
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(120));
        os::press_paste();
        windows::toast(&app, "Pasted as plain text");
    });
}

pub fn empty(app: &AppHandle) {
    shared(app).own.store(board().clear(), Relaxed);
    windows::toast(app, "System clipboard emptied. History is unchanged.");
}
