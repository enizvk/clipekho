//! Replaces secrets with a label, for "Paste safely". It looks for more than masking does,
//! because hiding a harmless word costs little here and a missed secret costs a lot.
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::{classify, formats};

// The group `v` is the part to replace
static RULES: LazyLock<Vec<(&str, Regex)>> = LazyLock::new(|| {
    [
        ("PRIVATE KEY", r"(?s)(?P<v>-----BEGIN [A-Z ]*PRIVATE KEY.*?(?:-----END [A-Z ]*PRIVATE KEY[A-Z ]*-----|\z))"),
        ("TOKEN", r#"(?i)\bauthorization["']?\s*[:=]\s*["']?(?:(?:bearer|basic|token|apikey|digest)\s+)?(?P<v>[^\s"'<$][^"'\r\n]*)"#),
        ("TOKEN", r"(?i)\bbearer\s+(?P<v>[A-Za-z0-9._~+/=-]{12,})"),
        ("API KEY", r#"(?i)\b(?:x-api-key|x-auth-token|api-key)["']?\s*:\s*["']?(?P<v>[^\s"'<$]+)"#),
        ("COOKIE", r#"(?i)\b(?:set-)?cookie["']?\s*:\s*["']?(?P<v>[\w.-]+=[^"'\r\n]+)"#),
        ("PASSWORD", r"\b[a-zA-Z][a-zA-Z0-9+.-]*://[^\s/:@]*:(?P<v>[^\s/]+)@"),
        ("PASSWORD", r#"\bcurl\b[^\r\n]*?\s(?:-u|--user)[ =]*["']?[^\s:"']+:(?P<v>[^\s"'<$]+)"#),
        ("SECRET", r#"(?i)(?:password|passwd|pwd|passphrase|secret|token|api[_-]?key)[\w.-]*["']?\s*[:=]\s*(?:"(?P<v>[^"\r\n<$][^"\r\n]*)"|'(?P<w>[^'\r\n<$][^'\r\n]*)'|(?P<x>[^\s"'<$&;,][^\s"'&;,]*))"#),
    ]
    .map(|(n, p)| (n, Regex::new(p).expect("built-in pattern")))
    .into()
});

/// The safe text, and how many secrets were replaced
pub fn redact(text: &str) -> (String, usize) {
    let mut found: Vec<(Range<usize>, &str)> = classify::spans(text).chain(formats::spans(text)).collect();
    for (label, rule) in RULES.iter() {
        found.extend(rule.captures_iter(text).filter_map(|c| ["v", "w", "x"].iter().find_map(|g| c.name(g)).map(|m| (m.range(), *label))));
    }
    // Overlapping finds become one. The first one names it, and the widest one wins a tie.
    found.sort_by_key(|(r, _)| (r.start, std::cmp::Reverse(r.end)));
    let mut merged: Vec<(Range<usize>, &str)> = vec![];
    for (r, label) in found {
        match merged.last_mut() {
            Some((last, _)) if r.start < last.end => last.end = last.end.max(r.end),
            _ => merged.push((r, label)),
        }
    }
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    for (r, label) in &merged {
        out.push_str(&text[at..r.start]);
        out.push_str(&format!("[{label}]"));
        at = r.end;
    }
    out.push_str(&text[at..]);
    (out, merged.len())
}
