//! Measures load and search with a large history: cargo run --release -p clipekho-core --example speed
use std::time::Instant;

use clipekho_core::history::{Captured, History, Query};
use clipekho_core::settings::Settings;
use clipekho_core::{Key, Payload};

fn main() {
    let path = std::env::temp_dir().join(format!("clipekho-speed-{}.db", std::process::id()));
    let key = Key::from([1; 32]);
    let mut h = History::open(&path, &key).unwrap();
    h.set_settings(
        Settings {
            max: 100_000,
            keep: None,
            ..Default::default()
        },
        0,
    )
    .unwrap();
    let t = Instant::now();
    for i in 0..50_000i64 {
        let text = format!("clip number {i} {}", "some ordinary words to search through ".repeat(8));
        h.add(
            Captured {
                payload: Payload {
                    text: Some(text),
                    ..Default::default()
                },
                ..Default::default()
            },
            i,
        )
        .unwrap();
    }
    println!("add one     {:?}", t.elapsed() / 50_000);
    drop(h);
    let t = Instant::now();
    let h = History::open(&path, &key).unwrap();
    println!("load 50,000 {:?}", t.elapsed());
    for q in [
        "",
        "ordinary",
        "number 49999",
        "zzz",
        "ordianry",
        "wprds thruogh",
        "sesquipedalian",
    ] {
        let t = Instant::now();
        let n = h
            .query(&Query {
                text: q.into(),
                ..Default::default()
            })
            .len();
        println!("search {q:?}: {n} clips in {:?}", t.elapsed());
    }
    drop(h);
    for end in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{end}", path.display()));
    }
}
