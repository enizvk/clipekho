use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::Kind;
use crate::head;

pub struct Class {
    pub kind: Kind,
    pub code: bool,
    pub secret: Option<&'static str>,
}

fn re(s: &str) -> Regex {
    Regex::new(s).expect("built-in pattern")
}

static LINK: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^https?://[^\s/?#]+\S*$"));
static HEX: LazyLock<Regex> = LazyLock::new(|| re(r"^#(?:[0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$"));
static RGB: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)^rgba?\(\s*(\d{1,3})\s*,\s*(\d{1,3})\s*,\s*(\d{1,3})\s*(?:,\s*[\d.]+%?\s*)?\)$"));
static CODE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?m)^\s*(?:(?:git|cargo|yarn|npm|docker|kubectl|cd|ls|sudo|brew|curl|dotnet|python3?|ssh) \S|(?:export |pub |async )*(?:function|fn|class|const|let|var|def|import|using|namespace|interface|struct) .*[;{(:=]|#include|</?\w+[^>]*>\s*$|SELECT .* FROM )|[;{]\s*$",
    )
});
// The first part is the settings choice that covers it
static SECRETS: LazyLock<Vec<(&str, &str, Regex)>> = LazyLock::new(|| {
    [
        ("private_key", "Private key", r"-----BEGIN (?:[A-Z ]+ )?PRIVATE KEY"),
        ("api_key", "AWS access key", r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b"),
        (
            "api_key",
            "GitHub token",
            r"\b(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{40,})",
        ),
        ("api_key", "Slack token", r"\bxox[abeprs]-[A-Za-z0-9-]{10,}"),
        ("api_key", "Google API key", r"\bAIza[0-9A-Za-z_-]{35}"),
        (
            "api_key",
            "API key",
            r"\b(?:sk-[A-Za-z0-9_-]{20,}|[sr]k_live_[A-Za-z0-9]{16,})",
        ),
        (
            "api_key",
            "Login token",
            r"\beyJ[A-Za-z0-9_-]{8,}\.eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}",
        ),
    ]
    .map(|(id, name, p)| (id, name, re(p)))
    .into()
});

pub fn classify(text: &str) -> Class {
    let t = head(text).trim();
    let kind = if LINK.is_match(t) {
        Kind::Link
    } else if is_color(t) {
        Kind::Color
    } else {
        Kind::Text
    };
    Class {
        kind,
        code: kind == Kind::Text && CODE.is_match(t),
        secret: secrets(t).next().map(|(_, name)| name),
    }
}

fn is_color(t: &str) -> bool {
    HEX.is_match(t)
        || RGB
            .captures(t)
            .is_some_and(|c| (1..=3).all(|i| c[i].parse::<u16>().is_ok_and(|n| n <= 255)))
}

/// Every built-in secret in the text, as (settings id, name)
pub fn secrets(t: &str) -> impl Iterator<Item = (&'static str, &'static str)> + '_ {
    let card = std::iter::once_with(|| (!cards(t).is_empty()).then_some(("card", "Card number"))).flatten();
    SECRETS
        .iter()
        .filter(move |(_, _, r)| r.is_match(t))
        .map(|(id, name, _)| (*id, *name))
        .chain(card)
}

/// Where each built-in token or card number is, with a label
pub fn spans(t: &str) -> impl Iterator<Item = (Range<usize>, &'static str)> + '_ {
    let tokens = SECRETS
        .iter()
        .filter(|(id, _, _)| *id == "api_key")
        .flat_map(move |(_, _, r)| r.find_iter(t))
        .map(|m| (m.range(), "API KEY"));
    tokens.chain(cards(t).into_iter().map(|r| (r, "CARD NUMBER")))
}

/// Card numbers are one run of 14 to 19 digits, or grouped the way they are printed.
/// Other rows of numbers pass the checksum by chance too often.
fn cards(t: &str) -> Vec<Range<usize>> {
    const PRINTED: [&[usize]; 4] = [&[4, 4, 4, 4, 3], &[4, 4, 4, 4], &[4, 6, 5], &[4, 6, 4]];
    let b = t.as_bytes();
    let word = |i: usize| b.get(i).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
    let run = |from: usize| b[from..].iter().take(20).take_while(|c| c.is_ascii_digit()).count();
    let grouped = |from: usize, groups: &[usize]| {
        let mut i = from;
        for (n, len) in groups.iter().enumerate() {
            if n > 0 {
                if !matches!(b.get(i), Some(b' ' | b'-')) {
                    return None;
                }
                i += 1;
            }
            if i > b.len() || run(i) != *len {
                return None;
            }
            i += len;
        }
        Some(i)
    };
    // How many groups of 4 digits stand in a row
    let row = |from: usize| {
        let (mut n, mut i) = (0, from);
        while i < b.len() && run(i) == 4 {
            n += 1;
            i += 5;
            if !matches!(b.get(i - 1), Some(b' ' | b'-')) {
                break;
            }
        }
        n
    };
    let (mut found, mut at, mut row_end) = (vec![], 0, 0);
    while at < b.len() {
        if !b[at].is_ascii_digit() || (at > 0 && word(at - 1)) {
            at += 1;
            continue;
        }
        let first = run(at);
        if first == 4 && at >= row_end {
            let n = row(at);
            row_end = at + n * 5 - 1;
            // A long row is made of cards only when it splits into them, with room for one other number
            if n >= 8 && n % 4 > 1 {
                at = row_end;
                continue;
            }
        }
        let mastercard_2 = b
            .get(at..at + 4)
            .is_some_and(|p| (*b"2221"..=*b"2720").contains(&[p[0], p[1], p[2], p[3]]));
        let ok = |end: &usize| !word(*end) && luhn(&t[at..*end]);
        let end = if !(b'3'..=b'6').contains(&b[at]) && !mastercard_2 {
            None
        } else if (14..=19).contains(&first) {
            Some(at + first).filter(ok)
        } else {
            PRINTED.iter().filter_map(|g| grouped(at, g)).find(ok)
        };
        if let Some(end) = end {
            found.push(at..end);
        }
        at = end.unwrap_or(at + first);
    }
    found
}

fn luhn(s: &str) -> bool {
    let sum: u32 = s
        .chars()
        .rev()
        .filter_map(|c| c.to_digit(10))
        .enumerate()
        .map(|(i, d)| {
            if i % 2 == 0 {
                d
            } else if d > 4 {
                d * 2 - 9
            } else {
                d * 2
            }
        })
        .sum();
    sum.is_multiple_of(10)
}
