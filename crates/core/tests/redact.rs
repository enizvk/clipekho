use clipekho_core::redact::{masked, redact};

fn safe(t: &str) -> String {
    redact(t).0
}

#[test]
fn only_the_secret_part_is_replaced() {
    for (text, want) in [
        (
            "DB_HOST=db.example.com\nDB_PASSWORD=s3cretPassw0rd\n",
            "DB_HOST=db.example.com\nDB_PASSWORD=[SECRET]\n",
        ),
        (
            "curl -H \"Authorization: Bearer abc123def456\" https://api.example.com",
            "curl -H \"Authorization: Bearer [TOKEN]\" https://api.example.com",
        ),
        ("use Bearer 9f8e7d6c5b4a39281706 here", "use Bearer [TOKEN] here"),
        ("x-api-key: 9f8e7d6c", "x-api-key: [API KEY]"),
        (
            "curl -H 'Cookie: session=9f8e7d; theme=dark' x",
            "curl -H 'Cookie: [COOKIE]' x",
        ),
        (
            "postgres://admin:p@ss:w0rd@db.example.com:5432/app",
            "postgres://admin:[PASSWORD]@db.example.com:5432/app",
        ),
        (
            "curl -u admin:s3cret https://example.com",
            "curl -u admin:[PASSWORD] https://example.com",
        ),
        (
            "Server=db;User Id=sa;Password=abc;Encrypt=true",
            "Server=db;User Id=sa;Password=[SECRET];Encrypt=true",
        ),
        (
            "{\"password\": \"two words, here\", \"port\": 1}",
            "{\"password\": \"[SECRET]\", \"port\": 1}",
        ),
        (
            "id AKIAIOSFODNN7EXAMPLE, card 4242 4242 4242 4242.",
            "id [API KEY], card [CARD NUMBER].",
        ),
        (
            "https://x.com/?token=abcdef12&page=2",
            "https://x.com/?token=[SECRET]&page=2",
        ),
    ] {
        assert_eq!(safe(text), want);
    }
}

#[test]
fn a_secret_never_leaves_its_tail_behind() {
    assert_eq!(safe("password=abcdefgh$rest{more}"), "password=[SECRET]");
    assert_eq!(
        safe("a\n-----BEGIN RSA PRIVATE KEY-----\nMIIB\nxyz=\n-----END RSA PRIVATE KEY-----\nb"),
        "a\n[PRIVATE KEY]\nb"
    );
    assert_eq!(safe("-----BEGIN PRIVATE KEY-----\nMIIB cut off"), "[PRIVATE KEY]");
}

#[test]
fn it_counts_each_secret_once_and_leaves_ordinary_text_alone() {
    assert_eq!(redact("API_KEY=AKIAIOSFODNN7EXAMPLE\npassword: hunter22").1, 2);
    for text in [
        "Lunch at 12:30, bring the token of thanks",
        "password=${DB_PASS}",
        "password: <your password>",
        "https://example.com:8080/a@b",
        "Order 1234 5678 9012 3456",
    ] {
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
        let id = h
            .add(
                Captured {
                    payload: Payload {
                        text: Some(text.into()),
                        ..Default::default()
                    },
                    app_id: app.map(Into::into),
                    ..Default::default()
                },
                at,
            )
            .unwrap()
            .unwrap();
        h.safe_source(id).unwrap().redact()
    };
    assert_eq!(
        add("correct horse battery", Some("com.1password.1password"), 1),
        ("[PASSWORD]".into(), 1)
    );
    assert_eq!(add("key AKIAIOSFODNN7EXAMPLE", None, 2), ("key [API KEY]".into(), 1));
    assert_eq!(add("hello", None, 3), ("hello".into(), 0));
}

#[test]
fn only_the_value_is_dotted_when_there_is_text_around_it() {
    assert_eq!(
        masked("Authorization: Bearer abc123def456"),
        "Authorization: Bearer ••••••••"
    );
    assert_eq!(
        masked("DB_HOST=db.example.com\nDB_PASSWORD=test12345"),
        "DB_HOST=db.example.com\nDB_PASSWORD=••••••••"
    );
    assert_eq!(
        masked("postgres://admin:hunter22@db.example.com/shop"),
        "postgres://admin:••••••••@db.example.com/shop"
    );
    assert_eq!(
        masked("password: a-very-long-one-1234567890")
            .chars()
            .filter(|c| *c == '•')
            .count(),
        8,
        "the length says nothing"
    );
}

#[test]
fn everything_is_hidden_when_the_place_is_unclear() {
    for text in [
        "AKIAIOSFODNN7EXAMPLE",
        " \"AKIAIOSFODNN7EXAMPLE\";\n",
        "correct horse battery",
    ] {
        assert_eq!(masked(text), "", "{text}");
    }
    assert_eq!(
        masked(&format!("password: hunter2222 {}", "x".repeat(100_000))),
        "",
        "too long to check quickly"
    );
}

#[test]
fn a_1password_clip_shows_nothing_and_the_visible_words_can_be_searched() {
    use clipekho_core::history::{Captured, History, Query};
    use clipekho_core::{Key, Payload};
    let dir = tempfile::tempdir().unwrap();
    let mut h = History::open(&dir.path().join("t.db"), &Key::from([7; 32])).unwrap();
    for (i, (text, app)) in [
        ("note password: hunter2222", Some("com.1password.1password")),
        ("staging key AKIAIOSFODNN7EXAMPLE", None),
    ]
    .into_iter()
    .enumerate()
    {
        h.add(
            Captured {
                payload: Payload {
                    text: Some(text.into()),
                    ..Default::default()
                },
                app_id: app.map(Into::into),
                ..Default::default()
            },
            i as i64,
        )
        .unwrap();
    }
    let texts = |q: &str| {
        h.query(&Query {
            text: q.into(),
            ..Default::default()
        })
        .iter()
        .map(|m| m.text.clone())
        .collect::<Vec<_>>()
    };
    assert_eq!(texts(""), ["staging key ••••••••", ""]);
    assert_eq!(texts("staging"), ["staging key ••••••••"]);
    assert!(texts("hunter2222").is_empty() && texts("AKIAIOSFODNN7").is_empty());
}

/// Every part that must be gone, both from the list and from a safe paste
#[test]
fn no_part_of_a_secret_stays_readable() {
    let aws = "AKIAIOSFODNN7EXAMPLE";
    let aws_secret = "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY";
    for (text, parts) in [
        ("secrets:\n  password: hunter2222".to_string(), vec!["hunter2222"]),
        ("password:\n  hunter2222".into(), vec!["hunter2222"]),
        (
            "a: 1\npassword: |\n  first line\n  second line\nb: 2".into(),
            vec!["first", "second"],
        ),
        (
            "passwords:\n  - hunter2222\n  - other3333\nb: 2".into(),
            vec!["hunter2222", "other3333"],
        ),
        (
            format!("Access key ID,Secret access key\n{aws},{aws_secret}"),
            vec!["wJalr", "EXAMPLEKEY"],
        ),
        (format!("{aws}\nDB_PASS=hunter2222"), vec!["hunter2222"]),
        ("dbPass = 'hunter2222'".into(), vec!["hunter2222"]),
        ("4242 4242 4242 4242, 12/28, 123".into(), vec!["4242", "12/28", "123"]),
        ("4242 4242 4242 4242 12/28 123".into(), vec!["4242", "12/28", "123"]),
        (
            "4242424242424242\nexp: 12/2028\ncvv: 123".into(),
            vec!["4242", "12/2028", "123"],
        ),
        (
            "Server=a;Password=P@ss,w0rd99;Encrypt=true".into(),
            vec!["P@ss", "w0rd99"],
        ),
        ("DB_PASSWORD=abcdefgh&ijkl99".into(), vec!["abcdefgh", "ijkl99"]),
        ("DB_PASSWORD=abcdefgh;ijkl99".into(), vec!["abcdefgh", "ijkl99"]),
        (r#"{"password": "abcdefgh\"tail99"}"#.into(), vec!["abcdefgh", "tail99"]),
        (r#"{\"password\": \"abcdefgh99\"}"#.into(), vec!["abcdefgh99"]),
        (
            "curl -u 'admin:S3cr$tPass99' https://a.example".into(),
            vec!["S3cr", "tPass99"],
        ),
        (
            "curl -u 'admin:two words' https://a.example".into(),
            vec!["two", "words"],
        ),
        (
            r#"Cookie: sid=abcdefgh1234; prefs="a"; auth=9f8e7d6c5b4a"#.into(),
            vec!["abcdefgh1234", "9f8e7d6c5b4a"],
        ),
        (
            r#"Authorization: Digest username="bob", response="9f8e7d6c5b4a""#.into(),
            vec!["9f8e7d6c5b4a"],
        ),
        ("x-api-key: abcdefgh$ijkl99".into(), vec!["abcdefgh", "ijkl99"]),
        ("x-auth-token: abcdefgh$ijkl99".into(), vec!["abcdefgh", "ijkl99"]),
        (
            "password: correcthorse battery staple".into(),
            vec!["correct", "battery", "staple"],
        ),
        (r#"password := "hunter2222""#.into(), vec!["hunter2222"]),
        ("'password' => 'hunter2222'".into(), vec!["hunter2222"]),
        (r#"config["password"] = "hunter2222""#.into(), vec!["hunter2222"]),
        ("password === 'hunter2222'".into(), vec!["hunter2222"]),
        (format!("{aws}\npassword=\"abcdefgh12"), vec!["abcdefgh12"]),
        (r#"Pwd="ab""cd1234";Server=x"#.into(), vec!["cd1234"]),
        ("password = \"abc\" + \"def12345\"".into(), vec!["def12345"]),
    ] {
        let (sent, count) = redact(&text);
        assert!(count > 0, "nothing found in {text}");
        for part in parts {
            assert!(!sent.contains(part), "sent {part}: {sent}");
            assert!(!masked(&text).contains(part), "shown {part}: {}", masked(&text));
        }
    }
}

#[test]
fn the_text_around_a_value_survives() {
    for (text, want) in [
        (
            "secrets:\n  password: hunter2222\n  port: 1",
            "secrets:\n  password: [SECRET]\n  port: 1",
        ),
        (
            "Server=a;Password=P@ss,w0rd99;Encrypt=true",
            "Server=a;Password=[SECRET];Encrypt=true",
        ),
        (
            r#"{"password": "ab\"cd", "port": 1}"#,
            r#"{"password": "[SECRET]", "port": 1}"#,
        ),
        ("password := \"hunter2222\"", "password := \"[SECRET]\""),
        (
            "a: 1\npassword: |\n  one\n  two\nb: 2",
            "a: 1\npassword: |\n  [SECRET]\nb: 2",
        ),
        (
            "docker run -e \"DB_PASSWORD=two words\" app",
            "docker run -e \"DB_PASSWORD=[SECRET]\" app",
        ),
        ("PASSWORD=\nDEBUG=true", "PASSWORD=\nDEBUG=true"),
        ("mysql --password=$DB_PASS -h db", "mysql --password=$DB_PASS -h db"),
        (
            "let t = Token::from_the_server(1);",
            "let t = Token::from_the_server(1);",
        ),
        ("secrets:\n  something_long: 1", "secrets:\n  something_long: 1"),
        ("X-Api-Key:\nContent-Type: json", "X-Api-Key:\nContent-Type: json"),
        ("\"tokens\": {\n  \"max\": 5\n}", "\"tokens\": {\n  \"max\": 5\n}"),
    ] {
        assert_eq!(safe(text), want);
    }
}

#[test]
fn the_whole_clip_is_hidden_when_the_rest_may_hold_another_secret() {
    for text in [
        "AKIAIOSFODNN7EXAMPLE\nlogin hunter2222",
        "AKIAIOSFODNN7EXAMPLE next qWeRtYuIoPaSdFgHjK",
        "4242 4242 4242 4242 for Bob, born 1980",
    ] {
        assert_eq!(masked(text), "", "{text}");
    }
    assert_eq!(masked("my card is 4242 4242 4242 4242"), "my card is ••••••••");
}

#[test]
fn a_long_line_full_of_secrets_is_quick() {
    for unit in [
        "password=\"x\\\" ",
        "4242 4242 4242 4242 ",
        "token=ab ",
        "a;pwd=\"b\";",
        "curl -u a ",
    ] {
        let text = unit.repeat(60_000 / unit.len());
        let began = std::time::Instant::now();
        redact(&text);
        // Loose on purpose: GitHub's machines are slow. It is here to catch a hang.
        assert!(began.elapsed().as_secs() < 5, "{unit}: {:?}", began.elapsed());
    }
}

#[test]
fn lists_shell_words_and_values_over_several_lines_are_hidden_to_their_end() {
    for (text, parts) in [
        ("client_secret:\n  dGVzdHNlY3JldHZhbA==", vec!["dGVzd"]),
        (
            "passwords:\n- hunter22\n- swordfish\nb: 2",
            vec!["hunter22", "swordfish"],
        ),
        (
            "\"api_keys\": [\n  \"hunter2222\",\n  \"swordfish\"\n]",
            vec!["hunter2222", "swordfish"],
        ),
        ("DB_PASSWORD=$ecret,w0rd99", vec!["ecret", "w0rd99"]),
        ("DB_PASSWORD=:hunter2222", vec!["hunter2222"]),
        (r"curl -u 'admin:abcd'\''s99' https://a.b", vec!["abcd", "s99"]),
        ("curl -u admin:'pa ss99' https://a.b", vec!["pa ", "ss99"]),
        ("PASSWORD=\"line one\nline two\"\nb=2", vec!["line one", "line two"]),
        ("host=db user=bob password=abcdefgh;ij9", vec!["abcdefgh", "ij9"]),
        ("password:\ncorrect horse battery staple", vec!["correct", "staple"]),
        ("{ password:\nP@ss,w0rd99 }", vec!["w0rd99"]),
        ("- name: DB_PASSWORD\n  value: swordfish", vec!["swordfish"]),
        (
            "{\"name\": \"DB_PASSWORD\", \"value\": \"swordfish\"}",
            vec!["swordfish"],
        ),
        ("<add key=\"Password\" value=\"swordfish\"/>", vec!["swordfish"]),
        ("<dbPassword>swordfish</dbPassword>", vec!["swordfish"]),
    ] {
        let (sent, count) = redact(text);
        assert!(count > 0, "nothing found in {text}");
        for part in parts {
            assert!(!sent.contains(part), "sent {part}: {sent}");
            assert!(!masked(text).contains(part), "shown {part}: {}", masked(text));
        }
    }
    for text in [
        "How to reset your password:\nOpen the settings page and pick a new one",
        "- name: PORT\n  value: 8080",
        "password=$DB_PASS, then go",
    ] {
        assert_eq!(redact(text), (text.to_string(), 0));
    }
}
