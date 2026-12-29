//! Which apps the "Open with" menu offers for a copied file.
use std::path::Path;

use serde::Serialize;

use crate::settings::Opener;

#[derive(Debug, Serialize)]
pub struct Choices {
    /// The app picked last for this file type, or the default app
    pub last: Option<Opener>,
    pub default: Option<Opener>,
    pub others: Vec<Opener>,
}

impl Choices {
    pub fn find(&self, path: &str) -> Option<&Opener> {
        self.last
            .iter()
            .chain(&self.default)
            .chain(&self.others)
            .find(|o| o.path == path)
    }
}

pub fn choices(default: Option<Opener>, mut others: Vec<Opener>, picked: Option<Opener>) -> Choices {
    others.extend(picked.clone());
    others.retain(|o| default.as_ref().is_none_or(|d| d.path != o.path));
    others.sort_by_key(|o| (o.name.to_lowercase(), o.path.clone()));
    others.dedup_by(|a, b| a.path == b.path);
    Choices {
        last: picked.or_else(|| default.clone()),
        default,
        others,
    }
}

/// The key an app is remembered under: the extension, or "/" for a folder
pub fn type_of(path: &str) -> String {
    let p = Path::new(path);
    if p.is_dir() {
        return "/".into();
    }
    p.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}
