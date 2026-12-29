//! Settings as a file, to move them to another computer. Holds no clips, lists or keys.
use std::collections::HashSet;

use serde_json::{Value, json};

use crate::formats;
use crate::rules::Filter;
use crate::settings::{Action, Settings};
use crate::{Error, Result};

const APP: &str = "Clipekho";
/// Earlier names, still in older files
const OLD_APPS: [&str; 2] = ["ekClipboard", "Ekho"];
const VERSION: u64 = 1;
/// These describe this computer or this moment, so they never travel
const LOCAL: [&str; 8] = [
    "lastList",
    "lastCards",
    "cardsWidth",
    "listWidth",
    "previewWidth",
    "listHeight",
    "paused",
    "openWith",
];

pub fn export(s: &Settings) -> Vec<u8> {
    let mut v = serde_json::to_value(s).expect("settings are plain data");
    if let Some(o) = v.as_object_mut() {
        for k in LOCAL {
            o.remove(k);
        }
    }
    serde_json::to_vec_pretty(&json!({ "app": APP, "version": VERSION, "settings": v }))
        .expect("settings are plain data")
}

/// Checks everything, so a bad file changes nothing.
pub fn import(file: &[u8], current: &Settings) -> Result<Settings> {
    let mut v: Value =
        serde_json::from_slice(file).map_err(|_| Error::Invalid("This is not a Clipekho settings file."))?;
    if v["app"] != APP && !OLD_APPS.iter().any(|n| v["app"] == *n) {
        return Err(Error::Invalid("This is not a Clipekho settings file."));
    }
    if v["version"] != VERSION {
        return Err(Error::Invalid("This file was made by another version of Clipekho."));
    }
    let mut s: Settings = serde_json::from_value(v["settings"].take())
        .map_err(|_| Error::Invalid("This settings file has a value that isn't valid."))?;
    s.keep_places(current);
    s.paused = current.paused;
    s.check()?;
    Filter::new(&s.exclusions, "/")
        .map_err(|_| Error::Invalid("This settings file has an exclusion rule that isn't valid."))?;
    let mut seen = HashSet::new();
    if !s
        .keys
        .values()
        .filter(|k| !k.is_empty())
        .all(|k| usable(k) && seen.insert(k))
    {
        return Err(Error::Invalid("This settings file has a shortcut that isn't valid."));
    }
    Ok(s)
}

/// The privacy choices that protect less after an import, so the user can be asked first
pub fn weaker(old: &Settings, new: &Settings) -> Vec<String> {
    let mut all = vec![];
    let mut add = |worse: bool, text: &str| {
        if worse {
            all.push(text.to_string());
        }
    };
    let (o, n) = (&old.exclusions, &new.exclusions);
    add(
        old.hide_from_capture && !new.hide_from_capture,
        "Hide during screen sharing: off",
    );
    add(o.other.concealed && !n.other.concealed, "Private clips: saved");
    add(
        new.secret_lifetime().unwrap_or(0) > old.secret_lifetime().unwrap_or(0),
        "Hidden clips: kept longer",
    );
    let apps = o
        .apps
        .iter()
        .filter(|a| a.on)
        .any(|a| !n.apps.iter().any(|b| b.on && b.id == a.id));
    let content = o.content.iter().filter(|r| r.on).any(|r| !n.content.contains(r));
    let fewer = apps
        || content
        || o.files.iter().any(|f| !n.files.contains(f))
        || o.kinds.iter().any(|k| !n.kinds.contains(k))
        || (o.other.transient && !n.other.transient)
        || (o.other.remote && !n.other.remote);
    add(fewer, "Exclusions: fewer rules");
    let strength = |s: &Settings, id: &str, default| match s.formats.get(id).copied().unwrap_or(default) {
        Action::Off => 0,
        Action::Mask => 1,
        Action::Skip => 2,
    };
    for (id, name, default) in formats::choices() {
        let after = strength(new, id, default);
        add(
            after < strength(old, id, default),
            &format!("{name}: {}", if after == 0 { "shown" } else { "saved, but hidden" }),
        );
    }
    all
}

/// A plain letter would make typing in the search impossible
fn usable(combo: &str) -> bool {
    let parts: Vec<_> = combo.split('+').collect();
    let (key, mods) = parts.split_last().expect("split gives at least one part");
    let function = key.strip_prefix('f').is_some_and(|n| n.parse::<u8>().is_ok());
    function || mods.iter().any(|m| ["mod", "ctrl", "alt"].contains(m))
}
