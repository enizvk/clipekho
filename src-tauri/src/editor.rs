//! Opens a long text in an editor. An editor needs a normal file, so the text leaves the encrypted history until Clipekho quits.
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use tauri::AppHandle;

/// The temporary folder belongs to this account and is left out of backups. WebKit already uses the plain ID there.
pub fn folder(app: &AppHandle) -> PathBuf {
    std::env::temp_dir().join(format!(
        "{}{}",
        app.config().identifier,
        if cfg!(debug_assertions) { ".dev-open" } else { ".open" }
    ))
}

pub fn write(folder: &Path, id: i64, text: &str) -> io::Result<String> {
    let (mut dir, mut new) = (fs::DirBuilder::new(), OpenOptions::new());
    dir.recursive(true);
    new.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        dir.mode(0o700);
        new.mode(0o600);
    }
    dir.create(folder)?;
    let path = folder.join(format!("clip-{id}.txt"));
    if path.exists() {
        fs::remove_file(&path)?;
    }
    new.open(&path)?.write_all(text.as_bytes())?;
    Ok(path.to_string_lossy().into())
}

/// Runs at the start too, for copies left by a crash
pub fn clear(folder: &Path) {
    match fs::remove_dir_all(folder) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => eprintln!("could not delete the opened copies: {e}"),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copy_is_private_and_goes_away() {
        let root = std::env::temp_dir().join(format!("clipekho-editor-test-{}", std::process::id()));
        let file = write(&root, 7, "a: 1\n").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "a: 1\n");
        write(&root, 7, "short").unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "short",
            "opened again, nothing old stays at the end"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&root).unwrap().permissions().mode() & 0o777, 0o700);
            assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        }
        clear(&root);
        assert!(!root.exists());
        clear(&root);
    }
}
