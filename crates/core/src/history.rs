use std::collections::HashSet;
use std::path::Path;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::classify::classify;
use crate::files;
use crate::formats;
use crate::fuzzy::Word;
use crate::images;
use crate::redact::{masked, redact};
use crate::rules::from_1password;
use crate::settings::Action;
use crate::settings::Settings;
use crate::store::Store;
use crate::{Error, Key, Kind, List, Meta, Payload, Result, SCAN};

pub const UNDO_MS: i64 = 5000;
/// Longest text kept in memory for the list and search
const SHOWN: usize = 16 * 1024;
fn start(text: &str) -> String {
    text[..text.floor_char_boundary(SHOWN)].into()
}

#[derive(Default)]
pub struct Captured {
    pub payload: Payload,
    pub app: Option<String>,
    pub app_id: Option<String>,
    /// The page a browser says the text came from
    pub source: Option<String>,
    pub formats: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Query {
    pub text: String,
    pub list: Option<i64>,
    pub kind: Option<Kind>,
}

/// `from` is included, `to` is not. `kept` also covers pinned clips and clips in lists.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Clear {
    pub from: i64,
    pub to: i64,
    pub kept: bool,
}

struct Entry {
    meta: Meta,
    /* lowercase search text */ hay: String,
}
impl From<Meta> for Entry {
    fn from(meta: Meta) -> Self {
        let hay = [
            &meta.title,
            &meta.secret,
            &Some(meta.text.clone()),
            &meta.app,
            &meta.image_text,
        ]
        .into_iter()
        .flatten()
        .map(|s| s.to_lowercase())
        .collect::<Vec<_>>()
        .join("\n");
        Self { meta, hay }
    }
}

struct Undo {
    meta: Meta,
    payload: Payload,
    thumb: Option<Vec<u8>>,
    until: i64,
}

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
            store,
            damaged,
            undo: None,
        })
    }

    pub fn damaged(&self) -> usize {
        self.damaged
    }
    pub fn count(&self) -> usize {
        self.clips.len()
    }
    pub fn lists(&self) -> &[List] {
        &self.lists
    }
    pub fn settings(&self) -> &Settings {
        &self.settings
    }
    pub fn payload(&self, id: i64) -> Result<Payload> {
        self.store.payload(id)
    }
    pub fn thumb(&self, id: i64) -> Result<Option<Vec<u8>>> {
        self.store.thumb(id)
    }
    pub fn get(&self, id: i64) -> Result<&Meta> {
        Ok(&self.clips[self.find(id)?].meta)
    }
    /// The newest unpinned clip, so a pin never takes the place of the last copy
    pub fn newest(&self) -> Option<&Meta> {
        self.clips.iter().map(|e| &e.meta).find(|m| !m.pinned)
    }

    fn find(&self, id: i64) -> Result<usize> {
        self.clips.iter().position(|e| e.meta.id == id).ok_or(Error::Missing)
    }

    /// Newest first. Clips that only match when a typo is forgiven come last.
    pub fn query(&self, q: &Query) -> Vec<&Meta> {
        let words: Vec<Word> = q.text.to_lowercase().split_whitespace().map(Word::new).collect();
        let (mut exact, mut close) = (vec![], vec![]);
        for e in &self.clips {
            if q.list.is_some_and(|l| e.meta.list != Some(l)) || q.kind.is_some_and(|k| !is_kind(&e.meta, k)) {
                continue;
            }
            if words.iter().all(|w| w.exact(&e.hay)) {
                exact.push(&e.meta);
            } else if self.settings.fuzzy && words.iter().all(|w| w.close(&e.hay)) {
                close.push(&e.meta);
            }
        }
        exact.append(&mut close);
        exact
    }

    /// The text for the preview. A huge clip shows only its start, which is already in memory.
    pub fn preview_text(&self, id: i64) -> Result<String> {
        let m = self.get(id)?;
        if m.size > SCAN as u64 && m.secret.is_none() {
            return Ok(m.text.clone());
        }
        Ok(self.payload(id)?.text.unwrap_or_default())
    }

    /// What "Paste safely" works on. Too big fails, because a half checked text is not safe.
    pub fn safe_source(&self, id: i64) -> Result<SafeSource> {
        let m = self.get(id)?;
        if m.size > SCAN as u64 {
            return Err(Error::Invalid("Only text up to 1 MB can be pasted safely."));
        }
        let text = self
            .payload(id)?
            .text
            .filter(|t| !t.is_empty())
            .ok_or(Error::Invalid("Only text can be pasted safely."))?;
        Ok(SafeSource {
            text,
            secret: m.secret.clone(),
        })
    }

    /// The newest image whose text was not read yet
    pub fn unread_image(&self) -> Option<i64> {
        self.clips
            .iter()
            .map(|e| &e.meta)
            .find(|m| is_kind(m, Kind::Image) && m.image_text.is_none())
            .map(|m| m.id)
    }

    /// Saves the text found in an image, without its secrets. Empty means there is none.
    pub fn set_image_text(&mut self, id: i64, text: &str) -> Result<()> {
        let i = self.find(id)?;
        let safe = redact(text).0;
        let meta = Meta {
            image_text: Some(start(&safe)),
            ..self.clips[i].meta.clone()
        };
        self.store.save_meta(&meta)?;
        self.clips[i] = meta.into();
        Ok(())
    }

    /// Saves a clip. None means there was nothing worth saving.
    pub fn add(&mut self, c: Captured, now: i64) -> Result<Option<i64>> {
        match prepare(c, now) {
            Some(r) => self.add_ready(r, now),
            None => Ok(None),
        }
    }

    pub fn add_ready(&mut self, Ready(mut meta, payload, thumb): Ready, now: i64) -> Result<Option<i64>> {
        if self.judge(&mut meta, &payload) == Some(Action::Skip) {
            return Ok(None);
        }
        if meta.secret.is_some() && self.settings.secret_lifetime().is_none() {
            return Ok(None);
        }
        let old = self.clips.iter().position(|e| e.meta.hash == meta.hash);
        if let Some(i) = old {
            let o = &self.clips[i].meta;
            (meta.id, meta.pinned, meta.list, meta.title, meta.image_text) = (
                o.id,
                o.pinned,
                o.list,
                o.title.clone(),
                o.image_text.clone().filter(|_| o.kind == Kind::Image),
            );
        } else {
            meta.id = self.next_id;
            self.next_id += 1;
        }
        self.store.save(&meta, &payload, thumb.as_deref())?;
        if let Some(i) = old {
            self.clips.remove(i);
        }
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
    pub fn touch(&mut self, id: i64, now: i64) -> Result<()> {
        self.update(id, |m| m.at = now)
    }

    pub fn toggle_pin(&mut self, id: i64) -> Result<()> {
        self.update(id, |m| m.pinned = !m.pinned)
    }

    pub fn set_title(&mut self, id: i64, title: &str) -> Result<()> {
        let t: String = title.trim().chars().take(200).collect();
        self.update(id, |m| m.title = (!t.is_empty()).then_some(t))
    }

    pub fn set_list(&mut self, id: i64, list: Option<i64>) -> Result<()> {
        if list.is_some_and(|l| !self.lists.iter().any(|x| x.id == l)) {
            return Err(Error::Missing);
        }
        self.update(id, |m| m.list = list)
    }

    /// Hides a new clip's text when a choice says so. A 1Password clip keeps its label.
    fn judge(&self, meta: &mut Meta, payload: &Payload) -> Option<Action> {
        let text = payload.text.as_deref()?;
        let (action, name) = formats::find(text, &self.settings.formats)?;
        meta.text = if meta.secret.is_some() {
            String::new()
        } else {
            start(&masked(text))
        };
        meta.secret.get_or_insert_with(|| name.into());
        Some(action)
    }

    /// Replaces the text. The old formatting would not match, so it goes away.
    pub fn edit_text(&mut self, id: i64, text: &str, now: i64) -> Result<()> {
        let i = self.find(id)?;
        let old = self.clips[i].meta.clone();
        if matches!(old.kind, Kind::Image | Kind::File) {
            return Err(Error::Invalid("Only text can be edited."));
        }
        if text.trim().is_empty() {
            return Err(Error::Invalid("The text can't be empty."));
        }
        let c = Captured {
            payload: Payload {
                text: Some(text.into()),
                ..Default::default()
            },
            app: old.app,
            app_id: old.app_id,
            source: None,
            formats: vec![],
        };
        let (mut meta, payload, _) = describe(c, old.at).ok_or(Error::Invalid("The text can't be empty."))?;
        // You are editing a saved clip, so "don't save" only hides it
        self.judge(&mut meta, &payload);
        meta.hidden_at = now;
        // The same text in another clip would make a duplicate
        if let Some(twin) = self
            .clips
            .iter()
            .find(|e| e.meta.hash == meta.hash && e.meta.id != id)
            .map(|e| e.meta.id)
        {
            self.drop_ids(&[twin])?;
        }
        (meta.id, meta.pinned, meta.list, meta.title) = (id, old.pinned, old.list, old.title);
        self.store.save(&meta, &payload, None)?;
        let _ = self.store.tidy();
        let i = self.find(id)?;
        self.clips.remove(i);
        self.insert(meta);
        Ok(())
    }

    pub fn remove(&mut self, id: i64, now: i64) -> Result<()> {
        let meta = self.get(id)?.clone();
        // A damaged clip can still be deleted, just not brought back
        self.undo = match (self.store.payload(id), self.store.thumb(id)) {
            (Ok(payload), Ok(thumb)) => Some(Undo {
                meta,
                payload,
                thumb,
                until: now + UNDO_MS,
            }),
            _ => None,
        };
        self.drop_ids(&[id])
    }

    pub fn restore(&mut self, now: i64) -> Result<bool> {
        let Some(u) = self.undo.take() else { return Ok(false) };
        if now >= u.until || self.stale(&u.meta, &self.settings, now) {
            return Ok(false);
        }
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
        // Using a secret does not keep it alive
        if m.secret.is_some() && s.secret_lifetime().is_none_or(|t| now - m.hidden_since() >= t) {
            return true;
        }
        !kept(m) && s.keep.is_some_and(|k| now - m.at > k.ms())
    }

    fn extra<'a>(&self, clips: impl Iterator<Item = &'a Meta>, s: &Settings, now: i64) -> Vec<i64> {
        let mut room = s.max as usize;
        clips
            .filter(|m| {
                if self.stale(m, s, now) {
                    return true;
                }
                if kept(m) {
                    return false;
                }
                let over = room == 0;
                room = room.saturating_sub(1);
                over
            })
            .map(|m| m.id)
            .collect()
    }

    fn privacy_changed(&self, s: &Settings) -> bool {
        let old = &self.settings;
        (&s.formats, s.secrets, s.secrets_minutes) != (&old.formats, old.secrets, old.secrets_minutes)
    }

    /// What the privacy settings make of the clips already saved: the ones to relabel, and the ones to delete
    fn review(&self, s: &Settings, now: i64) -> (Vec<Meta>, Vec<i64>) {
        let (mut changed, mut skipped) = (vec![], vec![]);
        for m in self.clips.iter().map(|e| &e.meta) {
            if matches!(m.kind, Kind::Image | Kind::File) {
                continue;
            }
            // A damaged clip stays as it is
            let Ok(Payload { text: Some(text), .. }) = self.store.payload(m.id) else {
                continue;
            };
            let format = formats::find(&text, &s.formats);
            if format.is_some_and(|(a, _)| a == Action::Skip) {
                skipped.push(m.id);
                continue;
            }
            // The 1Password tag is not stored, so keep what was decided at the copy
            let one_password =
                m.secret.as_deref() == Some("1Password") || from_1password(m.app_id.as_deref(), None, &[]);
            let secret = one_password.then_some("1Password").or(format.map(|(_, name)| name));
            if m.secret.as_deref() == secret {
                continue;
            }
            let shown = match secret {
                None => start(&text),
                _ if one_password => String::new(),
                _ => start(&masked(&text)),
            };
            changed.push(Meta {
                secret: secret.map(Into::into),
                text: shown,
                hidden_at: if m.secret.is_none() { now } else { m.hidden_at },
                ..m.clone()
            });
        }
        (changed, skipped)
    }

    fn trim(&mut self, now: i64) -> Result<usize> {
        let ids = self.extra(self.clips.iter().map(|e| &e.meta), &self.settings, now);
        if !ids.is_empty() {
            self.drop_ids(&ids)?;
        }
        Ok(ids.len())
    }

    /// Run this on a timer. Returns how many clips went away.
    pub fn expire(&mut self, now: i64) -> Result<usize> {
        if self.undo.as_ref().is_some_and(|u| now >= u.until) {
            self.undo = None;
        }
        self.trim(now)
    }

    /// Run this before the app closes
    pub fn tidy(&self) -> Result<()> {
        self.store.tidy()
    }

    /// How many clips these settings would delete right now
    pub fn would_trim(&self, s: &Settings, now: i64) -> usize {
        let (changed, skipped) = if self.privacy_changed(s) {
            self.review(s, now)
        } else {
            Default::default()
        };
        let after = self
            .clips
            .iter()
            .map(|e| &e.meta)
            .filter(|m| !skipped.contains(&m.id))
            .map(|m| changed.iter().find(|c| c.id == m.id).unwrap_or(m));
        skipped.len() + self.extra(after, s, now).len()
    }

    pub fn set_settings(&mut self, s: Settings, now: i64) -> Result<usize> {
        s.check()?;
        let (changed, skipped) = if self.privacy_changed(&s) {
            self.review(&s, now)
        } else {
            Default::default()
        };
        self.store.put("settings", &s)?;
        // Undo would bring back a clip as it was before
        if self.privacy_changed(&s) {
            self.undo = None;
        }
        self.settings = s;
        for meta in changed {
            self.store.save_meta(&meta)?;
            let i = self.find(meta.id)?;
            self.clips[i] = meta.into();
        }
        if !skipped.is_empty() {
            self.drop_ids(&skipped)?;
        }
        Ok(skipped.len() + self.trim(now)?)
    }

    fn in_range(&self, c: &Clear) -> Vec<i64> {
        self.clips
            .iter()
            .map(|e| &e.meta)
            .filter(|m| (c.from..c.to).contains(&m.at) && (c.kept || !kept(m)))
            .map(|m| m.id)
            .collect()
    }
    pub fn would_clear(&self, c: &Clear) -> usize {
        self.in_range(c).len()
    }
    pub fn clear(&mut self, c: &Clear) -> Result<usize> {
        self.undo = None;
        let ids = self.in_range(c);
        self.drop_ids(&ids)?;
        self.store.compact()?;
        Ok(ids.len())
    }

    pub fn add_list(&mut self, name: &str, color: &str) -> Result<i64> {
        let name: String = name.trim().chars().take(40).collect();
        if name.is_empty() {
            return Err(Error::Invalid("Enter a name."));
        }
        let id = self.lists.iter().map(|l| l.id).max().unwrap_or(0) + 1;
        let mut lists = self.lists.clone();
        lists.push(List {
            id,
            name,
            color: color.into(),
        });
        self.store.put("lists", &lists)?;
        self.lists = lists;
        Ok(id)
    }

    pub fn remove_list(&mut self, id: i64) -> Result<()> {
        let inside: Vec<i64> = self
            .query(&Query {
                list: Some(id),
                ..Default::default()
            })
            .iter()
            .map(|m| m.id)
            .collect();
        for c in inside {
            self.set_list(c, None)?;
        }
        let lists: Vec<List> = self.lists.iter().filter(|l| l.id != id).cloned().collect();
        self.store.put("lists", &lists)?;
        self.lists = lists;
        Ok(())
    }
}

/// A clip that is ready to save. Making one can be slow for big images, so do it without holding the history.
pub struct Ready(Meta, Payload, Option<Vec<u8>>);
/// Kept apart from the history, so the slow search runs without holding it
pub struct SafeSource {
    text: String,
    secret: Option<String>,
}
impl SafeSource {
    /// The text with its secrets replaced, and how many there were
    pub fn redact(self) -> (String, usize) {
        if self.secret.as_deref() == Some("1Password") {
            return ("[PASSWORD]".into(), 1);
        }
        match redact(&self.text) {
            // It is hidden for a reason, so it never goes out as it is
            (_, 0) if self.secret.is_some() => ("[SECRET]".into(), 1),
            safe => safe,
        }
    }
}

pub fn prepare(c: Captured, now: i64) -> Option<Ready> {
    describe(c, now).map(|(m, p, t)| Ready(m, p, t))
}

/// A copied image file is a file and an image
fn is_kind(m: &Meta, k: Kind) -> bool {
    m.kind == k || (k == Kind::Image && m.files.iter().any(|f| files::is_picture(f)))
}

pub fn kind_of(p: &Payload) -> Kind {
    match &p.text {
        _ if !p.files.is_empty() => Kind::File,
        Some(t) if !t.is_empty() => classify(t).kind,
        _ => Kind::Image,
    }
}

fn kept(m: &Meta) -> bool {
    m.pinned || m.list.is_some()
}

/// Works out the kind, preview and search text of new content.
fn describe(c: Captured, now: i64) -> Option<(Meta, Payload, Option<Vec<u8>>)> {
    let private = from_1password(c.app_id.as_deref(), c.source.as_deref(), &c.formats);
    let mut p = c.payload;
    let mut m = Meta {
        app: c.app,
        app_id: c.app_id,
        created: now,
        at: now,
        ..Default::default()
    };
    let mut thumb = None;
    if !p.files.is_empty() {
        m.kind = Kind::File;
        m.files = p.files.clone();
        m.text = p
            .files
            .iter()
            .map(|f| f.rsplit(['/', '\\']).find(|s| !s.is_empty()).unwrap_or(f))
            .collect::<Vec<_>>()
            .join(", ");
        p = Payload {
            files: p.files,
            ..Default::default()
        };
    } else if let Some(text) = p.text.as_ref().filter(|t| !t.is_empty()) {
        let class = classify(text);
        (m.kind, m.code) = (class.kind, class.code);
        m.lines = text.bytes().filter(|b| *b == b'\n').count() as u64 + u64::from(!text.ends_with('\n'));
        m.rich = p.html.is_some() || p.rtf.is_some();
        // The other secrets depend on settings, which judge applies
        m.secret = private.then(|| "1Password".into());
        if m.secret.is_none() {
            m.text = start(text);
        }
        p.image = None;
    } else {
        let r = images::prepare(p.image.take()?)?;
        m.kind = Kind::Image;
        (m.width, m.height, thumb) = (r.width, r.height, Some(r.thumb));
        p = Payload {
            image: Some(r.png),
            ..Default::default()
        };
    }
    m.size = p.size() as u64;
    let mut h = Sha256::new();
    h.update([m.kind as u8]);
    h.update(p.text.as_deref().unwrap_or_default());
    h.update(p.image.as_deref().unwrap_or_default());
    for f in &p.files {
        h.update(f);
        h.update([0]);
    }
    m.hash = h.finalize().to_vec();
    Some((m, p, thumb))
}
