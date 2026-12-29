#![cfg(any(target_os = "macos", windows))]

#[test]
fn lists_installed_fonts_sorted_and_without_hidden_ones() {
    let all = clipekho_platform::fonts();
    assert!(all.iter().any(|f| f == "Arial"), "{all:?}");
    assert!(all.iter().all(|f| !f.starts_with(['.', '@'])));
    assert!(all.is_sorted_by_key(|f| f.to_lowercase()));
}
