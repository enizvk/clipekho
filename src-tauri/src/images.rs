//! clip://localhost/thumb/12, /full/12, /file/12, /filethumb/12 and /icon/com.app.id
//! Files are asked for by clip number, so a page can't read any other path.
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;
use std::time::SystemTime;

use clipekho_core::files::{self, Picture};
use clipekho_platform as os;
use tauri::http::{Response, StatusCode, header};
use tauri::{AppHandle, UriSchemeResponder};

use crate::state::shared;

pub fn serve(app: &AppHandle, path: &str, reply: UriSchemeResponder) {
    let mut parts = path.trim_start_matches('/').splitn(2, '/');
    let (what, id) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    let png = |b| ("image/png", b);
    let found = match what {
        "icon" => os::app_icon(id).map(png),
        "thumb" => id
            .parse()
            .ok()
            .and_then(|id| shared(app).history().thumb(id).ok()?)
            .map(png),
        "full" => id
            .parse()
            .ok()
            .and_then(|id| shared(app).history().payload(id).ok()?.image)
            .map(png),
        "file" | "filethumb" => {
            let file = id
                .parse()
                .ok()
                .and_then(|id| shared(app).history().payload(id).ok()?.files.into_iter().next())
                .map(PathBuf::from);
            let small = what == "filethumb";
            // Disks can be slow, and macOS may ask the user first
            thread::spawn(move || {
                reply.respond(response(
                    file.and_then(|f| if small { thumb(&f) } else { files::picture(&f) }),
                ))
            });
            return;
        }
        _ => None,
    };
    reply.respond(response(found));
}

fn response(found: Option<Picture>) -> Response<Vec<u8>> {
    let status = if found.is_some() {
        StatusCode::OK
    } else {
        StatusCode::NOT_FOUND
    };
    let (mime, body) = found.unwrap_or(("image/png", Vec::new()));
    // Decrypted pictures must not end up in a disk cache
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CACHE_CONTROL, "no-store")
        .body(body)
        .expect("valid headers")
}

/// Recent thumbnails, in memory only. The lock also keeps it to one big decode at a time.
fn thumb(path: &Path) -> Option<Picture> {
    static RECENT: Mutex<VecDeque<(PathBuf, SystemTime, Picture)>> = Mutex::new(VecDeque::new());
    const MAX: usize = 60;
    let changed = path.metadata().ok()?.modified().ok()?;
    let mut recent = RECENT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, _, p)) = recent.iter().find(|(f, t, _)| f == path && *t == changed) {
        return Some(p.clone());
    }
    let p = files::thumb(path)?;
    if recent.len() == MAX {
        recent.pop_front();
    }
    recent.push_back((path.into(), changed, p.clone()));
    Some(p)
}
