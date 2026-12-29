//! Exclusion rules. A clip that matches any active rule is never saved.
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};

use crate::{Kind, Payload};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppRule {
    pub id: String,
    pub name: String,
    pub on: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleKind {
    Path,
    Text,
    Regex,
    Format,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContentRule {
    pub on: bool,
    pub name: String,
    pub kind: RuleKind,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Other {
    pub concealed: bool,
    pub transient: bool,
    pub blank: bool,
    pub remote: bool,
    /// Characters, 0 is no limit
    pub min: usize,
    /// Megabytes, 0 is no limit
    pub max: usize,
}
impl Default for Other {
    fn default() -> Self {
        Self {
            concealed: true,
            transient: true,
            blank: true,
            remote: false,
            min: 0,
            max: 200,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Exclusions {
    pub apps: Vec<AppRule>,
    pub files: Vec<String>,
    pub kinds: Vec<Kind>,
    pub content: Vec<ContentRule>,
    pub other: Other,
}
impl Default for Exclusions {
    fn default() -> Self {
        let apps = if cfg!(windows) {
            [
                ("1password.exe", "1Password"),
                ("bitwarden.exe", "Bitwarden"),
                ("keepassxc.exe", "KeePassXC"),
                ("keepass.exe", "KeePass"),
            ]
        } else {
            [
                ("com.1password.1password", "1Password"),
                ("com.bitwarden.desktop", "Bitwarden"),
                ("org.keepassxc.keepassxc", "KeePassXC"),
                ("com.apple.Passwords", "Passwords"),
            ]
        };
        Self {
            apps: apps
                .map(|(id, name)| AppRule {
                    id: id.into(),
                    name: name.into(),
                    on: false,
                })
                .into(),
            files: vec![],
            kinds: vec![],
            content: vec![],
            other: Other::default(),
        }
    }
}

/// A plain password looks like any other text, so where it came from has to tell
pub fn from_1password(app_id: Option<&str>, source: Option<&str>, formats: &[String]) -> bool {
    // The Mac app tags its own copies, also when another app is in front
    const TAG: &str = "com.agilebits.onepassword";
    const APPS: [&str; 3] = ["com.1password.1password", "com.agilebits.onepassword7", "1password.exe"];
    // The Chrome and Edge extensions
    const PAGES: [&str; 2] = [
        "chrome-extension://aeblfdkhhhdcdjpifhhbdiojplfjncoa/",
        "chrome-extension://dppgmdbiimibapkepcbdbmkaabgiofem/",
    ];
    formats.iter().any(|f| f == TAG)
        || app_id.is_some_and(|a| APPS.iter().any(|x| a.eq_ignore_ascii_case(x)))
        || source.is_some_and(|s| PAGES.iter().any(|x| s.starts_with(x)))
}

/// What is known before any content is read.
#[derive(Debug, Clone, Default)]
pub struct Peek {
    pub app: Option<String>,
    pub formats: Vec<String>,
    pub concealed: bool,
    pub transient: bool,
    pub remote: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RuleProblem {
    #[error("Enter something to match.")]
    Empty,
    #[error("This pattern is not valid. Check for an unclosed bracket.")]
    Invalid,
    #[error("This matches everything. Make it more specific.")]
    MatchesAll,
}

/// "jpg" and ".jpg" both mean "*.jpg".
pub fn tidy_glob(s: &str) -> Result<String, RuleProblem> {
    let s = s.trim();
    if s.is_empty() {
        return Err(RuleProblem::Empty);
    }
    if s.chars().all(|c| "*?.".contains(c)) {
        return Err(RuleProblem::MatchesAll);
    }
    Ok(if s.contains(['*', '?']) {
        s.into()
    } else if s.starts_with('.') {
        format!("*{s}")
    } else if s.contains('.') {
        s.into()
    } else {
        format!("*.{s}")
    })
}

fn glob(s: &str) -> Result<Regex, RuleProblem> {
    let body = regex::escape(&tidy_glob(s)?).replace(r"\*", ".*").replace(r"\?", ".");
    RegexBuilder::new(&format!("^{body}$"))
        .case_insensitive(true)
        .dot_matches_new_line(true)
        .build()
        .map_err(|_| RuleProblem::Invalid)
}

/// The first pattern that matches this file name
pub fn first_match(patterns: &[String], name: &str) -> Option<String> {
    patterns
        .iter()
        .find(|p| glob(p).is_ok_and(|g| g.is_match(name.trim())))
        .cloned()
}

/// Rules compiled once per settings change.
pub struct Filter {
    apps: Vec<String>,
    files: Vec<Regex>,
    kinds: Vec<Kind>,
    folders: Vec<Vec<String>>,
    words: Vec<String>,
    patterns: Vec<Regex>,
    formats: Vec<String>,
    other: Other,
}

impl Filter {
    pub fn new(e: &Exclusions, home: &str) -> Result<Self, RuleProblem> {
        let mut f = Self {
            apps: e.apps.iter().filter(|a| a.on).map(|a| a.id.to_lowercase()).collect(),
            files: e.files.iter().map(|g| glob(g)).collect::<Result<_, _>>()?,
            kinds: e.kinds.clone(),
            folders: vec![],
            words: vec![],
            patterns: vec![],
            formats: vec![],
            other: e.other.clone(),
        };
        // Rules that are off are checked too, so turning one on cannot fail later
        for r in &e.content {
            let v = r.value.trim();
            if v.is_empty() {
                return Err(RuleProblem::Empty);
            }
            let pattern = if r.kind == RuleKind::Regex {
                let p = Regex::new(v).map_err(|_| RuleProblem::Invalid)?;
                if p.is_match("") {
                    return Err(RuleProblem::MatchesAll);
                }
                Some(p)
            } else {
                None
            };
            if !r.on {
                continue;
            }
            match r.kind {
                RuleKind::Regex => f.patterns.extend(pattern),
                RuleKind::Text => f.words.push(v.to_lowercase()),
                RuleKind::Format => f.formats.push(v.to_lowercase()),
                RuleKind::Path => f.folders.push(parts(&match v.strip_prefix('~') {
                    Some(rest) => format!("{home}{rest}"),
                    None => v.into(),
                })),
            }
        }
        Ok(f)
    }

    pub fn skips_peek(&self, p: &Peek) -> bool {
        // 1Password marks everything private. Those are saved masked instead of skipped.
        let private = p.concealed && !from_1password(p.app.as_deref(), None, &p.formats);
        (self.other.concealed && private)
            || (self.other.transient && p.transient)
            || (self.other.remote && p.remote)
            || p.app.as_ref().is_some_and(|a| self.apps.contains(&a.to_lowercase()))
            || p.formats.iter().any(|t| self.formats.contains(&t.to_lowercase()))
    }

    pub fn skips(&self, kind: Kind, p: &Payload) -> bool {
        if self.kinds.contains(&kind) || (self.other.max > 0 && p.size() > self.other.max * 1024 * 1024) {
            return true;
        }
        if kind == Kind::File {
            return p.files.iter().any(|path| {
                let path = parts(path);
                path.last()
                    .is_some_and(|name| self.files.iter().any(|g| g.is_match(name)))
                    || self.folders.iter().any(|f| path.starts_with(f))
            });
        }
        let Some(text) = p.text.as_deref() else { return false };
        let t = text.trim();
        if (self.other.blank && t.is_empty()) || t.chars().take(self.other.min).count() < self.other.min {
            return true;
        }
        let low = if self.words.is_empty() {
            String::new()
        } else {
            text.to_lowercase()
        };
        self.words.iter().any(|w| low.contains(w)) || self.patterns.iter().any(|r| r.is_match(text))
    }
}

/// Path pieces with `..` resolved. Lowercase, because both systems ignore case by default.
fn parts(path: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for p in path.split(['/', '\\']) {
        match p {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            p => out.push(p.to_lowercase()),
        }
    }
    out
}
