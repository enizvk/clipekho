use clipekho_core::Kind;
use clipekho_core::classify::{Class, classify};

fn kind(s: &str) -> Kind {
    classify(s).kind
}
fn secret(s: &str) -> Option<&'static str> {
    classify(s).secret
}

#[test]
fn a_single_web_address_is_a_link() {
    assert_eq!(kind("https://tauri.app/learn/"), Kind::Link);
    assert_eq!(kind("  http://localhost:3000 \n"), Kind::Link);
}

#[test]
fn text_around_an_address_stays_text() {
    assert_eq!(kind("see https://tauri.app"), Kind::Text);
    assert_eq!(kind("https://"), Kind::Text);
    assert_eq!(kind("javascript:alert(1)"), Kind::Text);
}

#[test]
fn css_colors_are_colors() {
    for s in ["#fff", "#FF6650", "#ff665080", "rgb(255, 102, 80)", "rgba(1,2,3,0.5)"] {
        assert_eq!(kind(s), Kind::Color, "{s}");
    }
}

#[test]
fn near_colors_stay_text() {
    for s in ["#ff", "#ggg", "#12345", "rgb(300, 1, 1)", "#fff and more"] {
        assert_eq!(kind(s), Kind::Text, "{s}");
    }
}

#[test]
fn code_is_marked_for_the_mono_font() {
    let is_code = |s| matches!(classify(s), Class { code: true, .. });
    assert!(is_code("fn main() {\n    println!(\"hi\");\n}"));
    assert!(is_code("git log --oneline --graph -20"));
    assert!(!is_code("Can you review this before Monday?"));
}

#[test]
fn known_tokens_are_secrets() {
    assert_eq!(secret("AKIAIOSFODNN7EXAMPLE"), Some("AWS access key"));
    assert_eq!(
        secret(&format!("token: ghp_{}", "a1B2".repeat(9))),
        Some("GitHub token")
    );
    assert_eq!(secret("-----BEGIN OPENSSH PRIVATE KEY-----\nabc"), Some("Private key"));
    assert_eq!(secret(&format!("sk-ant-api03-{}", "x9".repeat(20))), Some("API key"));
    assert_eq!(
        secret("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0.c2lnbmF0dXJlMTIz"),
        Some("Login token")
    );
}

#[test]
fn card_numbers_need_a_valid_checksum() {
    assert_eq!(secret("4242 4242 4242 4242"), Some("Card number"));
    assert_eq!(secret("4242-4242-4242-4243"), None);
    assert_eq!(secret("Order 48213, ref 1766840000000"), None);
}

#[test]
fn a_link_with_a_token_is_still_a_secret() {
    let c = classify("https://x.test/?key=AKIAIOSFODNN7EXAMPLE");
    assert_eq!((c.kind, c.secret), (Kind::Link, Some("AWS access key")));
}

#[test]
fn a_card_is_found_with_other_numbers_after_it() {
    for text in [
        "4242 4242 4242 4242 12/28 123",
        "4242 4242 4242 4242 123",
        "4242-4242-4242-4242 1",
        "3782 822463 10005",
    ] {
        assert_eq!(classify(text).secret, Some("Card number"), "{text}");
    }
    for text in ["4242 4242 4242 4243", "x4242424242424242", "4242424242424242x"] {
        assert_eq!(classify(text).secret, None, "{text}");
    }
}

#[test]
fn rows_of_numbers_are_not_cards() {
    // Every start and length in here passes the checksum somewhere, but no card is grouped like this
    for text in [
        "42 42 42 42 42 42 42 42",
        "424 242 424 242 424 2",
        "4242 4242 4242 42",
        "4242  4242  4242  4242",
        "2019 4242 4242 4242 4242 2020 2021 2022 2023 2024",
        "42424242 42424242",
    ] {
        assert_eq!(classify(text).secret, None, "{text}");
    }
    for text in [
        "5555 5555 5555 4444",
        "id 1001 4242 4242 4242 4242 1228",
        "4242 4242 4242 4242 5555 5555 5555 4444",
        "2223003122003222",
        "3056 930902 5904",
        "378282246310005",
    ] {
        assert_eq!(classify(text).secret, Some("Card number"), "{text}");
    }
}
