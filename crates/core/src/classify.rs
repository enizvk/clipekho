use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::head;
use crate::Kind;

pub struct Class {
    pub kind: Kind,
    pub code: bool,
    pub secret: Option<&'static str>,
}

fn re(s: &str) -> Regex { Regex::new(s).expect("built-in pattern") }

static LINK: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^https?://[^\s/?#]+\S*$"));
static HEX: LazyLock<Regex> = LazyLock::new(|| re(r"^#(?:[0-9a-fA-F]{3,4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})$"));
static RGB: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^rgba?\(\s*(\d{1,3})\s*,\s*(\d{1,3})\s*,\s*(\d{1,3})\s*(?:,\s*[\d.]+%?\s*)?\)$"));
static CODE: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?m)^\s*(?:(?:git|cargo|yarn|npm|docker|kubectl|cd|ls|sudo|brew|curl|dotnet|python3?|ssh) \S|(?:export |pub |async )*(?:function|fn|class|const|let|var|def|import|using|namespace|interface|struct) .*[;{(:=]|#include|</?\w+[^>]*>\s*$|SELECT .* FROM )|[;{]\s*$")
});
static CARD: LazyLock<Regex> = LazyLock::new(|| re(r"\b[3-6](?:[ -]?\d){13,18}\b"));
// The first part is the settings choice that covers it
static SECRETS: LazyLock<Vec<(&str, &str, Regex)>> = LazyLock::new(|| {
    [
        ("private_key", "Private key", r"-----BEGIN (?:[A-Z ]+ )?PRIVATE KEY"),
        ("api_key", "AWS access key", r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b"),
        ("api_key", "GitHub token", r"\b(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{40,})"),
        ("api_key", "Slack token", r"\bxox[abeprs]-[A-Za-z0-9-]{10,}"),
        ("api_key", "Google API key", r"\bAIza[0-9A-Za-z_-]{35}"),
        ("api_key", "API key", r"\b(?:sk-[A-Za-z0-9_-]{20,}|[sr]k_live_[A-Za-z0-9]{16,})"),
        ("api_key", "Login token", r"\beyJ[A-Za-z0-9_-]{8,}\.eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}"),
    ]
    .map(|(id, name, p)| (id, name, re(p)))
    .into()
});

pub fn classify(text: &str) -> Class {
    let t = head(text).trim();
    let kind = if LINK.is_match(t) { Kind::Link } else if is_color(t) { Kind::Color } else { Kind::Text };
    Class { kind, code: kind == Kind::Text && CODE.is_match(t), secret: secrets(t).next().map(|(_, name)| name) }
}

fn is_color(t: &str) -> bool {
    HEX.is_match(t) || RGB.captures(t).is_some_and(|c| (1..=3).all(|i| c[i].parse::<u16>().is_ok_and(|n| n <= 255)))
}

/// Every built-in secret in the text, as (settings id, name)
pub fn secrets(t: &str) -> impl Iterator<Item = (&'static str, &'static str)> + '_ {
    let card = std::iter::once_with(|| CARD.find_iter(t).any(|m| luhn(m.as_str())).then_some(("card", "Card number"))).flatten();
    SECRETS.iter().filter(move |(_, _, r)| r.is_match(t)).map(|(id, name, _)| (*id, *name)).chain(card)
}

/// Where each built-in token or card number is, with a label
pub fn spans(t: &str) -> impl Iterator<Item = (Range<usize>, &'static str)> + '_ {
    let tokens = SECRETS.iter().filter(|(id, _, _)| *id == "api_key").flat_map(move |(_, _, r)| r.find_iter(t)).map(|m| (m.range(), "API KEY"));
    tokens.chain(CARD.find_iter(t).filter(|m| luhn(m.as_str())).map(|m| (m.range(), "CARD NUMBER")))
}

fn luhn(s: &str) -> bool {
    let sum: u32 = s.chars().rev().filter_map(|c| c.to_digit(10)).enumerate()
        .map(|(i, d)| if i % 2 == 0 { d } else if d > 4 { d * 2 - 9 } else { d * 2 }).sum();
    sum.is_multiple_of(10)
}
