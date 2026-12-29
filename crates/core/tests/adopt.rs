use clipekho_core::adopt;
use std::fs;
use std::path::PathBuf;

fn dirs(name: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("clipekho-adopt-{name}-{}", std::process::id()));
    let (old, new) = (root.join("old"), root.join("new"));
    fs::create_dir_all(&old).unwrap();
    fs::create_dir_all(&new).unwrap();
    (old, new)
}

#[test]
fn a_history_from_the_old_folder_moves_to_the_new_one() {
    let (old, new) = dirs("move");
    for f in ["history.db", "history.db-wal"] {
        fs::write(old.join(f), f).unwrap();
    }
    adopt(&old, &new).unwrap();
    assert_eq!(fs::read_to_string(new.join("history.db")).unwrap(), "history.db");
    assert!(new.join("history.db-wal").exists() && !old.join("history.db").exists());
}

#[test]
fn an_existing_history_is_never_replaced() {
    let (old, new) = dirs("keep");
    fs::write(old.join("history.db"), "old").unwrap();
    fs::write(new.join("history.db"), "new").unwrap();
    adopt(&old, &new).unwrap();
    assert_eq!(fs::read_to_string(new.join("history.db")).unwrap(), "new");
    assert!(old.join("history.db").exists());
}
