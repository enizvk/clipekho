//! What the user chose for each kind of secret. Keys and cards are masked by default, the rest are off.
//! Token patterns are adapted from gitleaks (MIT, Copyright (c) 2019 Zachary Rice).

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::head;
use crate::classify::secrets;
use crate::settings::Action;

pub struct Format { pub id: &'static str, pub name: &'static str, pattern: &'static str }

const fn f(id: &'static str, name: &'static str, pattern: &'static str) -> Format { Format { id, name, pattern } }

// The ids are saved in settings, and the Privacy page lists the same ones
pub const FORMATS: &[Format] = &[
    f("auth_header", "Authorization header", r#"(?i)\bauthorization["']?\s*[:=]\s*["']?(?:bearer|basic|token|apikey)\s+[A-Za-z0-9._~+/-]{8,}"#),
    f("bearer", "Bearer token", r"\bBearer\s+[A-Za-z0-9._~+/-]{20,}"),
    f("api_header", "API key header", r#"(?i)\b(?:x-api-key|x-auth-token|api-key)["']?\s*:\s*["']?[A-Za-z0-9._~+/-]{8,}"#),
    f("cookie", "Cookie", r#"(?i)\b(?:set-)?cookie:\s*[\w.-]+=[^\s;"'<${]{8,}"#),
    f("link_password", "Password in a link", r"\b[a-zA-Z][a-zA-Z0-9+.-]*://[^\s/:@]+:[^\s/@<${]{3,}@"),
    f("connection", "Connection string", r#"(?i)(?:\b(?:password|pwd)=[^;\s"'<${]{3,};|;\s*(?:password|pwd)=[^;\s"'<${]{3,})"#),
    f("curl_user", "Password in a curl command", r#"\bcurl\b.*?\s(?:-u|--user)[ =]+["']?[^\s:"'<${]+:[^\s"'<${]{3,}"#),
    f("assignment", "Password or secret value", r#"(?i)(?:password|passwd|secret|token|api[_-]?key)[\w.-]*["']?\s*[:=]\s*["']?[^\s"'<${;,()]{8,}"#),
    f("gitlab", "GitLab token", r"\bglpat-[\w-]{20,}"),
    f("package", "Package registry token", r"\b(?:npm_[A-Za-z0-9]{36}|pypi-AgEIcHlwaS5vcmc[\w-]{50,})"),
    f("cloud", "Cloud token", r"(?:\bdo[opr]_v1_[a-f0-9]{64}|\bdapi[a-f0-9]{32}|\bhv[sb]\.[\w-]{90,}|\bdp\.pt\.[A-Za-z0-9]{43}|[A-Za-z0-9_~.]{3}\dQ~[A-Za-z0-9_~.-]{31,34})"),
    f("messaging", "Messaging or shop token", r"(?:hooks\.slack\.com/(?:services|workflows|triggers)/[A-Za-z0-9+/]{43,}|\bSG\.[A-Za-z0-9=_.-]{66}|\bSK[0-9a-fA-F]{32}\b|\bshp(?:at|ca|pa|ss)_[a-fA-F0-9]{32}|\b[0-9]{5,16}:A[\w-]{34}\b)"),
    f("work_tools", "Work tool token", r"(?:\bATATT3[\w=-]{100,}|\blin_api_[A-Za-z0-9]{40}|\bntn_[0-9]{11}[A-Za-z0-9]{35}|\bPMAK-[a-fA-F0-9]{24}-[a-fA-F0-9]{34}|\bglc_[A-Za-z0-9+/]{32,}|\bglsa_[A-Za-z0-9]{32}_[A-Fa-f0-9]{8}|\bNRAK-[A-Za-z0-9]{27}|\bhf_[A-Za-z]{34}\b)"),
    f("key_files", "Secret key", r"(?:\bA3-[A-Z0-9]{6}-(?:[A-Z0-9]{11}|[A-Z0-9]{6}-[A-Z0-9]{5})-[A-Z0-9]{5}-[A-Z0-9]{5}-[A-Z0-9]{5}\b|\bops_eyJ[A-Za-z0-9+/]{250,}|AGE-SECRET-KEY-1[0-9A-Z]{58})"),
];

static COMPILED: LazyLock<Vec<Regex>> = LazyLock::new(|| FORMATS.iter().map(|f| Regex::new(f.pattern).expect("built-in pattern")).collect());

/// The strictest choice among the formats found in the text
pub fn find(text: &str, chosen: &BTreeMap<String, Action>) -> Option<(Action, &'static str)> {
    let text = head(text);
    let choice = |id: &str, default| chosen.get(id).copied().unwrap_or(default);
    let built_in = secrets(text.trim()).map(|(id, name)| (choice(id, Action::Mask), name));
    let extra = FORMATS.iter().zip(COMPILED.iter())
        .filter_map(|(f, pattern)| { let a = choice(f.id, Action::Off); (a != Action::Off && pattern.is_match(text)).then_some((a, f.name)) });
    let mut masked = None;
    for (action, name) in built_in.chain(extra) {
        match action {
            Action::Skip => return Some((action, name)),
            Action::Mask => { masked.get_or_insert((action, name)); }
            Action::Off => {}
        }
    }
    masked
}

/// Is there any known secret, whatever the user chose?
pub fn any(text: &str) -> bool { secrets(text.trim()).next().is_some() || COMPILED.iter().any(|r| r.is_match(text)) }

/// Where each service token is. The other formats include text around the secret, so redact finds those itself.
pub fn spans(text: &str) -> impl Iterator<Item = (Range<usize>, &'static str)> + '_ {
    const TOKENS: [&str; 6] = ["gitlab", "package", "cloud", "messaging", "work_tools", "key_files"];
    FORMATS.iter().zip(COMPILED.iter()).filter(|(f, _)| TOKENS.contains(&f.id)).flat_map(move |(_, r)| r.find_iter(text)).map(|m| (m.range(), "API KEY"))
}
