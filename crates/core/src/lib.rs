//! History rules, encryption and storage. No OS calls in here.
pub mod classify;
mod crypto;
pub mod files;
pub mod formats;
pub mod fuzzy;
pub mod history;
pub mod images;
pub mod openers;
pub mod place;
pub mod redact;
pub mod rules;
pub mod settings;
mod store;
pub mod transfer;

/// The app got a new ID, so a history saved under the old one moves over. An existing one stays.
pub fn adopt(old: &std::path::Path, new: &std::path::Path) -> std::io::Result<()> {
    if new.join("history.db").exists() || !old.join("history.db").exists() { return Ok(()); }
    // The database goes last, so an interrupted move runs again
    for name in ["history.db-wal", "history.db-shm", "dev.key", "history.db"] {
        if old.join(name).exists() { std::fs::rename(old.join(name), new.join(name))?; }
    }
    Ok(())
}

use serde::{Deserialize, Serialize};

pub use crypto::Key;

/// Only this much of a text is searched for secrets, or a huge copy would freeze the app
pub const SCAN: usize = 1024 * 1024;
fn head(text: &str) -> &str { &text[..text.floor_char_boundary(SCAN)] }

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("The encryption key does not match this history.")]
    WrongKey,
    #[error("A stored record is damaged.")]
    Damaged,
    #[error("This clip or list no longer exists.")]
    Missing,
    #[error("{0}")]
    Invalid(&'static str),
    #[error("The history could not be read or written: {0}")]
    Db(#[from] rusqlite::Error),
}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Text,
    Link,
    Color,
    Image,
    File,
}

/// Full clip content. Only loaded for paste, copy and preview.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Payload {
    pub text: Option<String>,
    pub html: Option<String>,
    #[serde(with = "serde_bytes")]
    pub rtf: Option<Vec<u8>>,
    #[serde(with = "serde_bytes")]
    pub image: Option<Vec<u8>>,
    pub files: Vec<String>,
}

impl Payload {
    pub fn size(&self) -> usize {
        let len = |o: &Option<Vec<u8>>| o.as_ref().map_or(0, Vec::len);
        self.text.as_ref().map_or(0, String::len) + self.html.as_ref().map_or(0, String::len) + len(&self.rtf) + len(&self.image)
    }
}

/// What the list shows. Stays in memory, so it holds no secret values.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Meta {
    pub id: i64,
    pub kind: Kind,
    /// Shortened for long clips, empty for secrets
    pub text: String,
    pub title: Option<String>,
    /// What kind of secret this is, such as "AWS access key"
    pub secret: Option<String>,
    pub app: Option<String>,
    pub app_id: Option<String>,
    pub created: i64,
    /// Last copy or paste
    pub at: i64,
    pub pinned: bool,
    pub list: Option<i64>,
    pub files: Vec<String>,
    pub size: u64,
    pub width: u32,
    pub height: u32,
    pub rich: bool,
    pub code: bool,
    /// Of a text. 0 on clips saved before this existed.
    pub lines: u64,
    /// Text found inside an image, without its secrets. None means not read yet.
    pub image_text: Option<String>,
    #[serde(with = "serde_bytes")]
    pub hash: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct List {
    pub id: i64,
    pub name: String,
    pub color: String,
}
