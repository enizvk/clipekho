use clipekho_core::redact::redact;

fn safe(t: &str) -> String { redact(t).0 }

#[test]
fn only_the_secret_part_is_replaced() {
    for (text, want) in [
        ("DB_HOST=db.example.com\nDB_PASSWORD=s3cretPassw0rd\n", "DB_HOST=db.example.com\nDB_PASSWORD=[SECRET]\n"),
        ("curl -H \"Authorization: Bearer abc123def456\" https://api.example.com", "curl -H \"Authorization: Bearer [TOKEN]\" https://api.example.com"),
        ("use Bearer 9f8e7d6c5b4a39281706 here", "use Bearer [TOKEN] here"),
        ("x-api-key: 9f8e7d6c", "x-api-key: [API KEY]"),
        ("curl -H 'Cookie: session=9f8e7d; theme=dark' x", "curl -H 'Cookie: [COOKIE]' x"),
        ("postgres://admin:p@ss:w0rd@db.example.com:5432/app", "postgres://admin:[PASSWORD]@db.example.com:5432/app"),
        ("curl -u admin:s3cret https://example.com", "curl -u admin:[PASSWORD] https://example.com"),
        ("Server=db;User Id=sa;Password=abc;Encrypt=true", "Server=db;User Id=sa;Password=[SECRET];Encrypt=true"),
        ("{\"password\": \"two words, here\", \"port\": 1}", "{\"password\": \"[SECRET]\", \"port\": 1}"),
        ("id AKIAIOSFODNN7EXAMPLE, card 4242 4242 4242 4242.", "id [API KEY], card [CARD NUMBER]."),
        ("https://x.com/?token=abcdef12&page=2", "https://x.com/?token=[SECRET]&page=2"),
    ] { assert_eq!(safe(text), want); }
}

#[test]
fn a_secret_never_leaves_its_tail_behind() {
    assert_eq!(safe("password=abcdefgh$rest{more}"), "password=[SECRET]");
    assert_eq!(safe("a\n-----BEGIN RSA PRIVATE KEY-----\nMIIB\nxyz=\n-----END RSA PRIVATE KEY-----\nb"), "a\n[PRIVATE KEY]\nb");
    assert_eq!(safe("-----BEGIN PRIVATE KEY-----\nMIIB cut off"), "[PRIVATE KEY]");
}

#[test]
fn it_counts_each_secret_once_and_leaves_ordinary_text_alone() {
    assert_eq!(redact("API_KEY=AKIAIOSFODNN7EXAMPLE and password: hunter22").1, 2);
    for text in ["Lunch at 12:30, bring the token of thanks", "password=${DB_PASS}", "password: <your password>", "https://example.com:8080/a@b", "Order 1234 5678 9012 3456"] {
        assert_eq!(redact(text), (text.to_string(), 0));
    }
}

#[test]
fn a_hidden_clip_never_comes_out_unchanged() {
    use clipekho_core::history::{Captured, History};
    use clipekho_core::{Key, Payload};
    let dir = tempfile::tempdir().unwrap();
    let mut h = History::open(&dir.path().join("t.db"), &Key::from([7; 32])).unwrap();
    let mut add = |text: &str, app: Option<&str>, at| {
        let id = h.add(Captured { payload: Payload { text: Some(text.into()), ..Default::default() }, app_id: app.map(Into::into), ..Default::default() }, at).unwrap().unwrap();
        h.safe_source(id).unwrap().redact()
    };
    assert_eq!(add("correct horse battery", Some("com.1password.1password"), 1), ("[PASSWORD]".into(), 1));
    assert_eq!(add("key AKIAIOSFODNN7EXAMPLE", None, 2), ("key [API KEY]".into(), 1));
    assert_eq!(add("hello", None, 3), ("hello".into(), 0));
}
