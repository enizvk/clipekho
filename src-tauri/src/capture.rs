use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use clipekho_core::files::pictures;
use clipekho_core::history::{Captured, kind_of, prepare};
use clipekho_core::rules::Peek;
use clipekho_core::{Payload, log::size};
use clipekho_platform as os;
use tauri::{AppHandle, Manager};

use crate::log;
use crate::panel;
use crate::state::{board, clips_changed, now, shared};

/// How long a cleared clipboard may take to get its content
const SLOW_COPY: Duration = Duration::from_secs(10);

/// Spots new copies. Apps clear the clipboard first and big content arrives later, so an empty one is checked again.
struct Watch {
    last: i64,
    empty: Option<Instant>,
}
impl Watch {
    fn arrived(&mut self, current: i64, is_empty: impl FnOnce() -> bool, now: Instant) -> bool {
        if current == self.last {
            return false;
        }
        let waiting = is_empty();
        if waiting && now - *self.empty.get_or_insert(now) < SLOW_COPY {
            return false;
        }
        (self.last, self.empty) = (current, None);
        !waiting
    }
}

pub fn start(app: &AppHandle) {
    let (send, receive) = channel::<Captured>();
    let a = app.clone();
    // Decoding and encrypting big images must not block the main thread
    thread::spawn(move || {
        for c in receive {
            save(&a, c);
        }
    });

    let a = app.clone();
    thread::spawn(move || read_images(&a));

    let a = app.clone();
    thread::spawn(move || {
        let mut watch = Watch {
            last: board().changes(),
            empty: None,
        };
        let mut swept = Instant::now();
        loop {
            thread::sleep(Duration::from_millis(shared(&a).settings().interval));
            let current = board().changes();
            if shared(&a).missed.swap(false, Relaxed) {
                watch.last = -1;
            }
            if watch.arrived(
                current,
                || board().info().is_none_or(|i| i.formats.is_empty()),
                Instant::now(),
            ) {
                let (app, send) = (a.clone(), send.clone());
                let _ = a.run_on_main_thread(move || look(&app, current, &send));
            }
            if swept.elapsed() > Duration::from_secs(2) {
                swept = Instant::now();
                match shared(&a).history().expire(now()) {
                    Ok(0) => {}
                    Ok(n) => {
                        log::note("clips_expired", &[("count", (n as u64).into())]);
                        clips_changed(&a);
                    }
                    Err(e) => {
                        eprintln!("cleanup failed: {e}");
                        log::failed("cleanup_failed", &e);
                    }
                }
            }
        }
    });
}

/// Reads the text in saved images, one at a time, so search can find them
fn read_images(app: &AppHandle) {
    loop {
        let next = shared(app).history().unread_image();
        let Some(id) = next else {
            thread::sleep(Duration::from_secs(1));
            continue;
        };
        let clip = shared(app).history().payload(id).unwrap_or_default();
        // A damaged or missing image gets no text, or this would try it forever
        let Some(texts) = clip
            .image
            .into_iter()
            .chain(pictures(&clip.files))
            .map(|i| os::read_text(&i))
            .collect::<Option<Vec<_>>>()
        else {
            return;
        };
        let text = texts.join("\n").trim().to_string();
        // The clip may be gone by now
        if shared(app).history().set_image_text(id, &text).is_err() {
            thread::sleep(Duration::from_secs(1));
        }
        if !text.is_empty() {
            clips_changed(app);
        }
        thread::sleep(Duration::from_millis(200));
    }
}

fn look(app: &AppHandle, change: i64, send: &Sender<Captured>) {
    let s = shared(app);
    if s.own.load(Relaxed) == change {
        return;
    }
    let skip = |why: &'static str| log::note("copy_skipped", &[("why", why.into())]);
    if s.settings().paused {
        return skip("paused");
    }
    let b = board();
    let front = os::front_app();
    let before = b.changes();
    let Some(info) = b.info() else {
        return s.missed.store(true, Relaxed);
    };
    let formats = info.formats.clone();
    let peek = Peek {
        app: front.as_ref().map(|a| a.id.clone()),
        formats: info.formats,
        concealed: info.concealed,
        transient: info.transient,
        remote: info.remote,
    };
    if s.filter().skips_peek(&peek) {
        return skip("app_or_mark");
    }
    let Some(c) = b.read() else {
        return s.missed.store(true, Relaxed);
    };
    // A new copy came in between, so the marks above are not about this content. The next look gets it.
    if b.changes() != before {
        return;
    }
    let payload = Payload {
        text: c.text,
        html: c.html,
        rtf: c.rtf,
        image: c.image,
        files: c.files,
    };
    let _ = send.send(Captured {
        payload,
        app: front.as_ref().map(|a| a.name.clone()),
        app_id: front.map(|a| a.id),
        source: c.source,
        formats,
    });
}

fn save(app: &AppHandle, c: Captured) {
    let s = shared(app);
    if s.filter().skips(kind_of(&c.payload), &c.payload) {
        return log::note("copy_skipped", &[("why", "rule".into())]);
    }
    let (kind, bytes, began) = (kind_of(&c.payload), c.payload.size() as u64, Instant::now());
    let Some(ready) = prepare(c, now()) else {
        return log::note("copy_skipped", &[("why", "empty".into())]);
    };
    let added = s.history().add_ready(ready, now());
    match added {
        Ok(Some(_)) => {
            let open = app
                .get_webview_window(panel::LABEL)
                .is_some_and(|w| w.is_visible().unwrap_or(false));
            if !open {
                s.has_new.store(true, Relaxed);
            }
            log::note(
                "clip_saved",
                &[
                    ("kind", kind.name().into()),
                    ("size", size(bytes).into()),
                    ("ms", (began.elapsed().as_millis() as u64).into()),
                ],
            );
            clips_changed(app);
        }
        Ok(None) => log::note("copy_skipped", &[("why", "never_save".into())]),
        // Never log the content
        Err(e) => {
            eprintln!("could not save a clip: {e}");
            log::failed("save_failed", &e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_seen_before_its_content_arrived_is_looked_at_again() {
        let (t, mut w) = (Instant::now(), Watch { last: 1, empty: None });
        assert!(!w.arrived(1, || panic!("nothing changed"), t));
        assert!(!w.arrived(2, || true, t), "cleared, the content is still being written");
        assert!(w.arrived(2, || false, t + Duration::from_millis(300)));
        assert!(!w.arrived(2, || panic!("already seen"), t));
    }

    #[test]
    fn a_clipboard_that_stays_empty_is_not_checked_forever() {
        let (t, mut w) = (Instant::now(), Watch { last: 1, empty: None });
        assert!(!w.arrived(2, || true, t));
        assert!(!w.arrived(2, || true, t + SLOW_COPY));
        assert!(!w.arrived(2, || panic!("gave up"), t + SLOW_COPY * 2));
        assert!(w.arrived(3, || false, t + SLOW_COPY * 2), "the next copy still counts");
    }
}
