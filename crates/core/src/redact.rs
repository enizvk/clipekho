//! Replaces secrets with a label, for "Paste safely", and with dots for hidden clips.
//! When in doubt it hides more. A hidden harmless word costs little, a missed secret costs a lot.
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::formats::{indent, indent_at, is_value};
use crate::{classify, formats};

fn re(p: &str) -> Regex {
    Regex::new(p).expect("built-in pattern")
}

// Secrets with a clear shape. The group `v` is the part to replace.
static SHAPES: LazyLock<Vec<(&str, Regex)>> = LazyLock::new(|| {
    const NAMED: &str = r"[\w.:-]*(?:passw(?:or)?d|pwd|secret|token|api[_-]?key)[\w.:-]*";
    // A name and a value side by side, as in Kubernetes and .NET settings
    let pair =
        |v: &str| format!(r#"(?i)\b(?:name|key)["']?\s*[:=]\s*["']?{NAMED}["']?,?\s+["']?value["']?\s*[:=]\s*{v}"#);
    [
        (
            "PRIVATE KEY",
            r"(?s)(?P<v>-----BEGIN [A-Z ]*PRIVATE KEY.*?(?:-----END [A-Z ]*PRIVATE KEY[A-Z ]*-----|\z))".into(),
        ),
        ("TOKEN", r"(?i)\bbearer\s+(?P<v>[A-Za-z0-9._~+/=-]{12,})".into()),
        (
            "PASSWORD",
            r"\b[a-zA-Z][a-zA-Z0-9+.-]*://[^\s/:@]*:(?P<v>[^\s/]+)@".into(),
        ),
        ("SECRET", pair(r#""(?P<v>(?:\\.|[^"\\\r\n])+)"#)),
        ("SECRET", pair(r"'(?P<v>[^'\r\n]+)")),
        ("SECRET", pair(r#"(?P<v>[^\s"'][^\r\n]*)"#)),
        ("SECRET", format!(r"(?i)<{NAMED}>\s*(?P<v>[^<\s][^<]*)</")),
    ]
    .map(|(n, p)| (n, re(&p)))
    .into()
});

// Names with a value after them. `value` finds where it ends.
static NAMES: LazyLock<Vec<(&str, Regex)>> = LazyLock::new(|| {
    const SEP: &str = r#"(?P<close>\\?["'`])?\]?[ \t]*(?::=|=>|!?={1,3}|:)"#;
    [
        ("TOKEN", r"\bauthorization"),
        ("API KEY", r"\b(?:x-api-key|x-auth-token|api-key)"),
        ("COOKIE", r"\b(?:set-)?cookie"),
        (
            "SECRET",
            r"(?:passw(?:or)?d|pwd|passphrase|passcode|secret|token|credential|(?:api|access|private)[_-]?key|(?-i:[a-z]Pass\b)|(?:\b|_)(?:pass|pw|cvv2?|cvc2?)(?:_|\b))[\w.-]*",
        ),
    ]
    .map(|(n, p)| (n, re(&format!("(?i){p}{SEP}"))))
    .into()
});

static CURL: LazyLock<Regex> = LazyLock::new(|| re(r"\bcurl\b(?:[^\r\n]|\\\r?\n)*?\s(?:-u|--user)[ =]*"));
static SCHEME: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(?:bearer|basic|token|apikey|digest)\s+"));
static CONNECTION: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)(?:^|[;\x22'\s])(?:server|data source|host|user id|uid|user|username|database|initial catalog|encrypt|port)\s*=",
    )
});
/// A stand-in for a value, such as ${PASS}, $PASS, $(pass), {{pass}} or <your password>
static STAND_IN: LazyLock<Regex> =
    LazyLock::new(|| re(r#"^(?:\$\{[^}]*\}|\$\([^)]*\)|\$[A-Za-z_]+|\{\{[^}]*\}\}|<[^<>]*>)[,;)&]*(?:[\s"'`]|$)"#));
/// What often follows a card number: the expiry date and the code
static CARD_REST: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)^(?:[\s,;|:]*(?:exp(?:iry|ires|iration)?(?: date)?|valid(?: thru)?|cvv2?|cvc2?)?[\s,;|:.]*(?:\d{1,2} ?[/-] ?\d{2,4}|\d{3,4})\b){1,3}",
    )
});

const DOTS: &str = "••••••••";
/// Longer texts are hidden as a whole, so a copy never waits for the search
const QUICK: usize = 64 * 1024;

/// How far to look around a name. Further would be slow in a long text.
const NEAR: usize = 2000;

/// The text of a hidden clip with dots for each secret. Empty means hide it all, because there is
/// nothing around the secret to show, or the rest may hold another one.
pub fn masked(text: &str) -> String {
    if text.len() > QUICK {
        return String::new();
    }
    let ranges = find(text);
    // No pattern fits a "<>", so whatever still matches was missed above
    let rest = fill(text, &ranges, |_| "<>".into());
    let card = ranges.iter().any(|(_, label)| *label == "CARD NUMBER");
    if ranges.is_empty()
        || formats::any(&rest)
        || !rest.contains(char::is_alphanumeric)
        || rest.split(|c: char| !c.is_ascii_alphanumeric()).any(looks_random)
        || (card && rest.contains(|c: char| c.is_ascii_digit()))
    {
        return String::new();
    }
    fill(text, &ranges, |_| DOTS.into())
}

/// The safe text, and how many secrets were replaced
pub fn redact(text: &str) -> (String, usize) {
    let ranges = find(text);
    if formats::any(&fill(text, &ranges, |_| "<>".into())) {
        return ("[SECRET]".into(), ranges.len().max(1));
    }
    (fill(text, &ranges, |label| format!("[{label}]")), ranges.len())
}

/// Letters mixed with digits, or a long word with mixed case, may be a password or a key
fn looks_random(word: &str) -> bool {
    let has = |f: fn(&char) -> bool| word.chars().any(|c| f(&c));
    let digit = has(char::is_ascii_digit);
    let (lower, upper) = (has(char::is_ascii_lowercase), has(char::is_ascii_uppercase));
    (word.len() >= 8 && digit && (lower || upper)) || (word.len() >= 16 && lower && upper)
}

fn find(text: &str) -> Vec<(Range<usize>, &str)> {
    let mut found: Vec<(Range<usize>, &str)> = classify::spans(text)
        .map(|(r, label)| {
            let rest = (label == "CARD NUMBER")
                .then(|| CARD_REST.find(&text[r.end..]))
                .flatten();
            (r.start..r.end + rest.map_or(0, |m| m.end()), label)
        })
        .chain(formats::spans(text))
        .chain(aws_secrets(text))
        .collect();
    for (label, shape) in SHAPES.iter() {
        found.extend(
            shape
                .captures_iter(text)
                .filter_map(|c| c.name("v"))
                .filter(|m| !STAND_IN.is_match(m.as_str()))
                .map(|m| (m.range(), *label)),
        );
    }
    for (label, name) in NAMES.iter() {
        let (mut at, mut line_end) = (0, 0);
        while let Some(c) = name.captures_at(text, at) {
            let m = c.get_match();
            at = m.end();
            if at >= line_end {
                line_end = text[at..].find(['\r', '\n']).map_or(text.len(), |i| at + i);
            }
            let Some(mut r) = value(text, m.range(), line_end, c.name("close").is_some()) else {
                continue;
            };
            if *label == "TOKEN" {
                r.start += SCHEME.find(&text[r.clone()]).map_or(0, |s| s.end());
            }
            let v = &text[r.clone()];
            if !v.trim().is_empty() && !STAND_IN.is_match(v) && (*label != "COOKIE" || v.contains('=')) {
                // Names inside the value are hidden with it. Looking at each would be slow in a long line.
                at = at.max(r.end);
                found.push((r, *label));
            }
        }
    }
    found.extend(CURL.find_iter(text).filter_map(|m| {
        let r = argument(text, m.end());
        let start = r.start + text[r.clone()].find(':')? + 1;
        let v = &text[start..r.end];
        (!v.is_empty() && !STAND_IN.is_match(v)).then_some((start..r.end, "PASSWORD"))
    }));
    // Overlapping finds become one. The first one names it, and the widest one wins a tie.
    found.sort_by_key(|(r, _)| (r.start, std::cmp::Reverse(r.end)));
    let mut merged: Vec<(Range<usize>, &str)> = vec![];
    for (r, label) in found {
        match merged.last_mut() {
            Some((last, _)) if r.start < last.end => last.end = last.end.max(r.end),
            _ => merged.push((r, label)),
        }
    }
    merged
}

/// An AWS secret key has no prefix, only a length of 40
fn aws_secrets(text: &str) -> impl Iterator<Item = (Range<usize>, &'static str)> + '_ {
    static RUN: LazyLock<Regex> = LazyLock::new(|| re(r"[A-Za-z0-9/+]{40,}"));
    RUN.find_iter(text)
        .filter(|m| {
            let has = |f: fn(&u8) -> bool| m.as_str().as_bytes().iter().any(f);
            m.len() == 40 && has(u8::is_ascii_digit) && has(u8::is_ascii_lowercase) && has(u8::is_ascii_uppercase)
        })
        .map(|m| (m.range(), "SECRET"))
}

/// The value after a name and its separator, on a line that ends at `end`
fn value(text: &str, name: Range<usize>, end: usize, name_is_quoted: bool) -> Option<Range<usize>> {
    let (name, at) = (name.start, name.end);
    let start = end - text[at..end].trim_start_matches([' ', '\t']).len();
    let rest = &text[start..end];
    let word = text[..name]
        .trim_end_matches(|c: char| c.is_alphanumeric() || "_.-".contains(c))
        .len();
    match rest.trim_end() {
        "" | "|" | "|-" | "|+" | ">" | ">-" | ">+" => return next_lines(text, name, end, rest.trim().is_empty()),
        "{" | "(" | "{}" | "[]" | "{}," | "[]," => return None,
        // Token::new() is a path, not a value
        r if r.starts_with(':') && start == at && text[..at].ends_with(':') => return None,
        _ => {}
    }
    if rest.starts_with('[') {
        // A list, which may go on over the next lines
        return Some(start + 1..text[start..].find(']').map_or(end, |i| start + i));
    }
    if let Some(open) = quote(rest) {
        let inner = start + open.len();
        return Some(match closing(&text[inner..end], open) {
            // Something glued to the quote is part of the value, as in "ab""cd" or "ab" + "cd"
            Some(i) if ends_after(&text[inner + i + open.len()..end]) => inner..inner + i,
            Some(_) => start..end,
            // It may close on a later line
            None => {
                let near = text.floor_char_boundary(text.len().min(end + NEAR));
                inner..closing(&text[inner..near], open).map_or(end, |i| inner + i)
            }
        });
    }
    // A quote around the whole thing, as in "Cookie: a=b"
    let outer = if name_is_quoted {
        None
    } else {
        text[..word].chars().next_back().filter(|c| "\"'`".contains(*c))
    };
    let mut end = outer
        .and_then(|q| closing(rest, q.encode_utf8(&mut [0; 4])))
        .map_or(end, |i| start + i);
    let from = text.ceil_char_boundary(name.saturating_sub(NEAR));
    let line = text[from..name].rfind(['\r', '\n']).map_or(from, |i| from + i + 1);
    let near = text.floor_char_boundary(end.min(start + NEAR));
    let before = text[line..name].rsplit(char::is_whitespace).next().unwrap_or_default();
    if before.contains("://") {
        end = start
            + text[start..end]
                .find(|c: char| "&#\"'<>".contains(c) || c.is_whitespace())
                .unwrap_or(end - start);
    } else if CONNECTION.is_match(&text[line..near]) {
        // Only a ";" with another setting after it ends the value
        static NEXT: LazyLock<Regex> = LazyLock::new(|| re(r#";\s*(?:[A-Za-z][\w ]*=|["']?\s*$)"#));
        end = start + NEXT.find(&text[start..end]).map_or(end - start, |m| m.start());
    }
    Some(start..end)
}

/// The value below its name: one line, a list, or everything indented under it
fn next_lines(text: &str, name: usize, from: usize, plain: bool) -> Option<Range<usize>> {
    let own = indent_at(text, name);
    let (mut at, mut found) = (from, None::<Range<usize>>);
    for (i, line) in text[from..].split_inclusive('\n').enumerate() {
        let (start, content) = (at + indent(line), line.trim_end());
        let end = at + content.len();
        at += line.len();
        // The first piece is the end of the line with the name
        if i == 0 || content.is_empty() {
            continue;
        }
        let item = content.trim_start().starts_with("- ") && indent(line) == own;
        let inside = indent(line) > own || (plain && item);
        match &mut found {
            None if (plain && !is_value(line, own)) || (!plain && !inside) => return None,
            None => found = Some(start..end),
            Some(r) if inside => r.end = end,
            Some(_) => break,
        }
        if !inside {
            break;
        }
    }
    found
}

/// The quote a value starts with. JSON inside a string has escaped ones.
fn quote(s: &str) -> Option<&str> {
    ["\\\"", "\\'", "\"", "'", "`"]
        .into_iter()
        .find(|q| s.starts_with(q))
        .map(|q| &s[..q.len()])
}

/// Where the quote closes, without the escaped ones
fn closing(s: &str, quote: &str) -> Option<usize> {
    if quote.len() > 1 {
        return s.find(quote);
    }
    let mut escaped = false;
    s.char_indices()
        .find(|(_, c)| {
            let hit = !escaped && quote.starts_with(*c);
            escaped = !escaped && *c == '\\';
            hit
        })
        .map(|(i, _)| i)
}

fn ends_after(s: &str) -> bool {
    let next = s.trim_start_matches([' ', '\t']);
    let glued = s.len() == next.len() && !next.starts_with([',', ';', ')', '}', ']', '>', ':', '&', '|', '\\', '/']);
    next.is_empty() || !(glued || next.starts_with(['+', '.', '"', '\'', '`']))
}

/// One command line argument. Quoted and plain parts can be glued together.
fn argument(text: &str, at: usize) -> Range<usize> {
    let near = text.floor_char_boundary(text.len().min(at + NEAR));
    let line = at + text[at..near].find(['\r', '\n']).unwrap_or(near - at);
    let mut i = at;
    while let Some(c) = text[i..line].chars().next().filter(|c| !c.is_whitespace()) {
        i += c.len_utf8();
        match c {
            '\\' => i += text[i..line].chars().next().map_or(0, char::len_utf8),
            // A backslash means nothing between single quotes
            '\'' => i += text[i..line].find('\'').map_or(line - i, |n| n + 1),
            '"' => i += closing(&text[i..line], "\"").map_or(line - i, |n| n + 1),
            _ => {}
        }
    }
    let word = &text[at..i];
    // The quotes around the whole word stay
    match word.chars().next().filter(|q| "\"'".contains(*q)) {
        Some(q) if word.len() > 1 && word.ends_with(q) && word.matches(q).count() == 2 => at + 1..i - 1,
        _ => at..i,
    }
}

fn fill(text: &str, ranges: &[(Range<usize>, &str)], with: impl Fn(&str) -> String) -> String {
    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    for (r, label) in ranges {
        out.push_str(&text[at..r.start]);
        out.push_str(&with(label));
        at = r.end;
    }
    out.push_str(&text[at..]);
    out
}
