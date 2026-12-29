//! Times each step for one huge text: cargo run --release -p clipekho-core --example scan -- file.txt
use std::time::Instant;

use clipekho_core::history::{Captured, History, Query, prepare};
use clipekho_core::{Key, Payload};

fn main() {
    let text = std::fs::read_to_string(std::env::args().nth(1).expect("a text file")).expect("readable text");
    let path = std::env::temp_dir().join(format!("clipekho-scan-{}.db", std::process::id()));
    let mut h = History::open(&path, &Key::from([1; 32])).unwrap();
    let t = Instant::now();
    let ready = prepare(
        Captured {
            payload: Payload {
                text: Some(text),
                ..Default::default()
            },
            ..Default::default()
        },
        1,
    )
    .unwrap();
    println!("prepare {:?}", t.elapsed());
    let t = Instant::now();
    let id = h.add_ready(ready, 1).unwrap().unwrap();
    println!("save    {:?}", t.elapsed());
    let t = Instant::now();
    h.query(&Query {
        text: "zzz".into(),
        ..Default::default()
    });
    println!("search  {:?}", t.elapsed());
    let t = Instant::now();
    let _ = h.safe_source(id);
    println!("safe    {:?}", t.elapsed());
    let t = Instant::now();
    h.payload(id).unwrap();
    println!("read    {:?}", t.elapsed());
    drop(h);
    for end in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{end}", path.display()));
    }
}
