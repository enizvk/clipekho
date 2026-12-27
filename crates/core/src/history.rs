use std::collections::HashSet;
use std::path::Path;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::files;
use crate::classify::classify;
use crate::images;
use crate::settings::Settings;
use crate::store::Store;
use crate::{Error, Key, Kind, List, Meta, Payload, Result};

pub const UNDO_MS: i64 = 5000;
/// Longest text kept in memory for the list and search
const SHOWN: usize = 16 * 1024;

#[derive(Default)]
pub struct Captured {
    pub payload: Payload,
    pub app: Option<String>,
    pub app_id: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Query { pub text: String, pub list: Option<i64>, pub kind: Option<Kind> }

/// `from` is included, `to` is not. `kept` also covers pinned clips and clips in lists.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Clear { pub from: i64, pub to: i64, pub kept: bool }

struct Entry { meta: Meta, /* lowercase search text */ hay: String }
impl From<Meta> for Entry {
    fn from(meta: Meta) -> Self {
        let hay = [&meta.title, &meta.secret, &Some(meta.text.clone()), &meta.app].into_iter().flatten().map(|s| s.to_lowercase()).collect::<Vec<_>>().join("\n");
        Self { meta, hay }
    }
}

struct Undo { meta: Meta, payload: Payload, thumb: Option<Vec<u8>>, until: i64 }

pub struct History {
    store: Store,
    /// Newest first
    clips: Vec<Entry>,
    lists: Vec<List>,
    settings: Settings,
    undo: Option<Undo>,
    next_id: i64,
    damaged: usize,
}

impl History {
    pub fn open(path: &Path, key: &Key) -> Result<Self> {
        let store = Store::open(path, key)?;
        let (mut metas, damaged) = store.load()?;
        metas.sort_by_key(|m| std::cmp::Reverse((m.at, m.id)));
        Ok(Self {
            lists: store.get("lists")?.unwrap_or_default(),
            settings: store.get("settings")?.unwrap_or_default(),
            next_id: store.last_id()? + 1,
            clips: metas.into_iter().map(Entry::from).collect(),
            store, damaged, undo: None,
        })
    }

    pub fn damaged(&self) -> usize { self.damaged }
    pub fn lists(&self) -> &[List] { &self.lists }
    pub fn settings(&self) -> &Settings { &self.settings }
    pub fn payload(&self, id: i64) -> Result<Payload> { self.store.payload(id) }
    pub fn thumb(&self, id: i64) -> Result<Option<Vec<u8>>> { self.store.thumb(id) }
    pub fn get(&self, id: i64) -> Result<&Meta> { Ok(&self.clips[self.find(id)?].meta) }
    /// The newest unpinned clip, so a pin never takes the place of the last copy
    pub fn newest(&self) -> Option<&Meta> { self.clips.iter().map(|e| &e.meta).find(|m| !m.pinned) }

    fn find(&self, id: i64) -> Result<usize> { self.clips.iter().position(|e| e.meta.id == id).ok_or(Error::Missing) }

    pub fn query(&self, q: &Query) -> Vec<&Meta> {
        let words: Vec<String> = q.text.to_lowercase().split_whitespace().map(Into::into).collect();
        self.clips.iter()
            .filter(|e| q.list.is_none_or(|l| e.meta.list == Some(l)) && q.kind.is_none_or(|k| is_kind(&e.meta, k)) && words.iter().all(|w| e.hay.contains(w)))
            .map(|e| &e.meta).collect()
    }

    /// Saves a clip. None means there was nothing worth saving.
    pub fn add(&mut self, c: Captured, now: i64) -> Result<Option<i64>> {
        match prepare(c, now) { Some(r) => self.add_ready(r, now), None => Ok(None) }
    }

    pub fn add_ready(&mut self, Ready(mut meta, payload, thumb): Ready, now: i64) -> Result<Option<i64>> {
        if meta.secret.is_some() && self.settings.secrets.lifetime().is_none() { return Ok(None); }
        let old = self.clips.iter().position(|e| e.meta.hash == meta.hash);
        if let Some(i) = old {
            let o = &self.clips[i].meta;
            (meta.id, meta.pinned, meta.list, meta.title) = (o.id, o.pinned, o.list, o.title.clone());
        } else {
            meta.id = self.next_id;
            self.next_id += 1;
        }
        self.store.save(&meta, &payload, thumb.as_deref())?;
        if let Some(i) = old { self.clips.remove(i); }
        let id = meta.id;
        self.insert(meta);
        self.trim(now)?;
        Ok(Some(id))
    }

    fn insert(&mut self, meta: Meta) {
        let i = self.clips.partition_point(|e| e.meta.at > meta.at);
        self.clips.insert(i, meta.into());
    }

    fn update(&mut self, id: i64, change: impl FnOnce(&mut Meta)) -> Result<()> {
        let i = self.find(id)?;
        let mut meta = self.clips[i].meta.clone();
        change(&mut meta);
        self.store.save_meta(&meta)?;
        self.clips.remove(i);
        self.insert(meta);
        Ok(())
    }

    /// Marks a clip as just used
    pub fn touch(&mut self, id: i64, now: i64) -> Result<()> { self.update(id, |m| m.at = now) }

    pub fn toggle_pin(&mut self, id: i64) -> Result<()> { self.update(id, |m| m.pinned = !m.pinned) }

    pub fn set_title(&mut self, id: i64, title: &str) -> Result<()> {
        let t: String = title.trim().chars().take(200).collect();
        self.update(id, |m| m.title = (!t.is_empty()).then_some(t))
    }

    pub fn set_list(&mut self, id: i64, list: Option<i64>) -> Result<()> {
        if list.is_some_and(|l| !self.lists.iter().any(|x| x.id == l)) { return Err(Error::Missing); }
        self.update(id, |m| m.list = list)
    }

    /// Replaces the text. The old formatting would not match, so it goes away.
    pub fn edit_text(&mut self, id: i64, text: &str) -> Result<()> {
        let i = self.find(id)?;
        let old = self.clips[i].meta.clone();
        if matches!(old.kind, Kind::Image | Kind::File) { return Err(Error::Invalid("Only text can be edited.")); }
        if text.trim().is_empty() { return Err(Error::Invalid("The text can't be empty.")); }
        let c = Captured { payload: Payload { text: Some(text.into()), ..Default::default() }, app: old.app, app_id: old.app_id };
        let (mut meta, payload, _) = describe(c, old.at).ok_or(Error::Invalid("The text can't be empty."))?;
        // The same text in another clip would make a duplicate
        if let Some(twin) = self.clips.iter().find(|e| e.meta.hash == meta.hash && e.meta.id != id).map(|e| e.meta.id) { self.drop_ids(&[twin])?; }
        (meta.id, meta.pinned, meta.list, meta.title) = (id, old.pinned, old.list, old.title);
        self.store.save(&meta, &payload, None)?;
        let i = self.find(id)?;
        self.clips.remove(i);
        self.insert(meta);
        Ok(())
    }

    pub fn remove(&mut self, id: i64, now: i64) -> Result<()> {
        let meta = self.get(id)?.clone();
        // A damaged clip can still be deleted, just not brought back
        self.undo = match (self.store.payload(id), self.store.thumb(id)) {
            (Ok(payload), Ok(thumb)) => Some(Undo { meta, payload, thumb, until: now + UNDO_MS }),
            _ => None,
        };
        self.drop_ids(&[id])
    }

    pub fn restore(&mut self, now: i64) -> Result<bool> {
        let Some(u) = self.undo.take() else { return Ok(false) };
        if now >= u.until || self.stale(&u.meta, &self.settings, now) { return Ok(false); }
        self.store.save(&u.meta, &u.payload, u.thumb.as_deref())?;
        self.insert(u.meta);
        Ok(true)
    }

    fn drop_ids(&mut self, ids: &[i64]) -> Result<()> {
        self.store.delete(ids)?;
        let gone: HashSet<_> = ids.iter().collect();
        self.clips.retain(|e| !gone.contains(&e.meta.id));
        Ok(())
    }

    fn stale(&self, m: &Meta, s: &Settings, now: i64) -> bool {
        // A secret counts from the copy, so using it does not keep it alive
        if m.secret.is_some() && s.secrets.lifetime().is_none_or(|t| now - m.created >= t) { return true; }
        !kept(m) && s.keep.is_some_and(|k| now - m.at > k.ms())
    }

    fn extra(&self, s: &Settings, now: i64) -> Vec<i64> {
        let mut room = s.max.map_or(usize::MAX, |m| m as usize);
        self.clips.iter().filter(|e| {
            if self.stale(&e.meta, s, now) { return true; }
            if kept(&e.meta) { return false; }
            let over = room == 0;
            room = room.saturating_sub(1);
            over
        }).map(|e| e.meta.id).collect()
    }

    fn trim(&mut self, now: i64) -> Result<usize> {
        let ids = self.extra(&self.settings, now);
        if !ids.is_empty() { self.drop_ids(&ids)?; }
        Ok(ids.len())
    }

    /// Run this on a timer. Returns how many clips went away.
    pub fn expire(&mut self, now: i64) -> Result<usize> {
        if self.undo.as_ref().is_some_and(|u| now >= u.until) { self.undo = None; }
        self.trim(now)
    }

    /// How many clips these settings would delete right now
    pub fn would_trim(&self, s: &Settings, now: i64) -> usize { self.extra(s, now).len() }

    pub fn set_settings(&mut self, s: Settings, now: i64) -> Result<usize> {
        s.check()?;
        self.store.put("settings", &s)?;
        self.settings = s;
        self.trim(now)
    }

    fn in_range(&self, c: &Clear) -> Vec<i64> {
        self.clips.iter().map(|e| &e.meta).filter(|m| (c.from..c.to).contains(&m.at) && (c.kept || !kept(m))).map(|m| m.id).collect()
    }
    pub fn would_clear(&self, c: &Clear) -> usize { self.in_range(c).len() }
    pub fn clear(&mut self, c: &Clear) -> Result<usize> {
        self.undo = None;
        let ids = self.in_range(c);
        self.drop_ids(&ids)?;
        self.store.compact()?;
        Ok(ids.len())
    }

    pub fn add_list(&mut self, name: &str, color: &str) -> Result<i64> {
        let name: String = name.trim().chars().take(40).collect();
        if name.is_empty() { return Err(Error::Invalid("Enter a name.")); }
        let id = self.lists.iter().map(|l| l.id).max().unwrap_or(0) + 1;
        let mut lists = self.lists.clone();
        lists.push(List { id, name, color: color.into() });
        self.store.put("lists", &lists)?;
        self.lists = lists;
        Ok(id)
    }

    pub fn remove_list(&mut self, id: i64) -> Result<()> {
        let inside: Vec<i64> = self.query(&Query { list: Some(id), ..Default::default() }).iter().map(|m| m.id).collect();
        for c in inside { self.set_list(c, None)?; }
        let lists: Vec<List> = self.lists.iter().filter(|l| l.id != id).cloned().collect();
        self.store.put("lists", &lists)?;
        self.lists = lists;
        Ok(())
    }
}

/// A clip that is ready to save. Making one can be slow for big images, so do it without holding the history.
pub struct Ready(Meta, Payload, Option<Vec<u8>>);
pub fn prepare(c: Captured, now: i64) -> Option<Ready> { describe(c, now).map(|(m, p, t)| Ready(m, p, t)) }

/// A copied image file is a file and an image
fn is_kind(m: &Meta, k: Kind) -> bool { m.kind == k || (k == Kind::Image && m.files.iter().any(|f| files::is_picture(f))) }

pub fn kind_of(p: &Payload) -> Kind {
    match &p.text {
        _ if !p.files.is_empty() => Kind::File,
        Some(t) if !t.is_empty() => classify(t).kind,
        _ => Kind::Image,
    }
}

fn kept(m: &Meta) -> bool { m.pinned || m.list.is_some() }

/// Works out the kind, preview and search text of new content.
fn describe(c: Captured, now: i64) -> Option<(Meta, Payload, Option<Vec<u8>>)> {
    let mut p = c.payload;
    let mut m = Meta { app: c.app, app_id: c.app_id, created: now, at: now, ..Default::default() };
    let mut thumb = None;
    if !p.files.is_empty() {
        m.kind = Kind::File;
        m.files = p.files.clone();
        m.text = p.files.iter().map(|f| f.rsplit(['/', '\\']).find(|s| !s.is_empty()).unwrap_or(f)).collect::<Vec<_>>().join(", ");
        p = Payload { files: p.files, ..Default::default() };
    } else if let Some(text) = p.text.as_ref().filter(|t| !t.is_empty()) {
        let class = classify(text);
        (m.kind, m.code) = (class.kind, class.code);
        m.rich = p.html.is_some() || p.rtf.is_some();
        m.secret = class.secret.map(Into::into);
        if m.secret.is_none() { m.text = text[..text.floor_char_boundary(SHOWN)].into(); }
        p.image = None;
    } else {
        let r = images::prepare(p.image.take()?)?;
        m.kind = Kind::Image;
        (m.width, m.height, thumb) = (r.width, r.height, Some(r.thumb));
        p = Payload { image: Some(r.png), ..Default::default() };
    }
    m.size = p.size() as u64;
    let mut h = Sha256::new();
    h.update([m.kind as u8]);
    h.update(p.text.as_deref().unwrap_or_default());
    h.update(p.image.as_deref().unwrap_or_default());
    for f in &p.files { h.update(f); h.update([0]); }
    m.hash = h.finalize().to_vec();
    Some((m, p, thumb))
}
