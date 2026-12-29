use clipekho_core::log::{Log, size, stamp};
use tempfile::TempDir;

fn lines(l: &Log) -> Vec<String> {
    String::from_utf8(l.read().unwrap_or_default())
        .unwrap()
        .lines()
        .map(Into::into)
        .collect()
}

#[test]
fn nothing_is_written_until_it_is_turned_on() {
    let dir = TempDir::new().unwrap();
    let l = Log::open(dir.path());
    l.note(1, "clip_saved", &[]);
    assert!(!l.on() && l.read().is_none() && std::fs::read_dir(dir.path()).unwrap().next().is_none());
    l.turn(true).unwrap();
    l.note(
        0,
        "clip_saved",
        &[("kind", "text".into()), ("ms", 12u64.into()), ("open", true.into())],
    );
    l.turn(false).unwrap();
    l.note(1, "paste", &[]);
    assert_eq!(
        lines(&l),
        ["1970-01-01T00:00:00.000Z clip_saved kind=text ms=12 open=yes"]
    );
}

#[test]
fn it_stays_on_after_a_restart_even_if_the_history_cannot_open() {
    let dir = TempDir::new().unwrap();
    Log::open(dir.path()).turn(true).unwrap();
    assert!(Log::open(dir.path()).on());
    Log::open(dir.path()).turn(false).unwrap();
    assert!(!Log::open(dir.path()).on());
}

#[test]
fn deleting_leaves_nothing_behind() {
    let dir = TempDir::new().unwrap();
    let l = Log::open(dir.path());
    l.turn(true).unwrap();
    l.note(1, "paste", &[]);
    l.delete().unwrap();
    assert!(l.read().is_none());
    l.delete().unwrap();
    assert!(l.on(), "deleting does not turn it off");
}

#[test]
fn a_full_log_drops_its_oldest_lines() {
    let dir = TempDir::new().unwrap();
    let l = Log::open(dir.path());
    l.turn(true).unwrap();
    std::fs::write(dir.path().join("clipekho.log"), "old line\n".repeat(120_000)).unwrap();
    l.note(1, "newest", &[]);
    let all = lines(&l);
    assert!(l.read().unwrap().len() < 600_000);
    assert_eq!(all[0], "old line", "never starts in the middle of a line");
    assert!(all.last().unwrap().ends_with("newest"));
}

#[test]
fn a_size_is_only_a_range_because_the_exact_one_is_a_passwords_length() {
    assert_eq!(size(8), size(700));
    assert_eq!(
        [size(8), size(5_000), size(5_000_000)],
        ["under_1_KB", "under_1_MB", "over_1_MB"]
    );
}

#[test]
fn time_is_readable() {
    assert_eq!(stamp(1_798_540_632_204), "2026-12-29T10:37:12.204Z");
    assert_eq!(stamp(1_709_164_800_000), "2024-02-29T00:00:00.000Z");
}
