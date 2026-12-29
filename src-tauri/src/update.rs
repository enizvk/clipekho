//! Updates come from GitHub releases. The plugin rejects a download that is not signed with our key.

use std::time::Duration;

use clipekho_core::settings::Updates;
use tauri::AppHandle;
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::log;
use crate::state::{leave, shared};
use crate::windows;

pub async fn newer(app: &AppHandle) -> Result<Option<Update>, String> {
    let found = app.updater().map_err(|e| e.to_string())?.check().await;
    found
        .inspect_err(|_| log::note("update_check_failed", &[]))
        .map_err(|e| format!("Could not check for updates: {e}"))
}

pub async fn install(app: &AppHandle, update: Update) -> Result<(), String> {
    let done = async {
        let file = update.download(|_, _| {}, || {}).await?;
        // The Windows installer ends this process, without the usual exit
        if cfg!(windows) {
            leave(app);
        }
        // This checks the signature first
        update.install(file)
    };
    done.await
        .inspect_err(|_: &tauri_plugin_updater::Error| log::note("update_failed", &[]))
        .map_err(|e| format!("Could not install the update: {e}"))
}

/// Once a day, unless the user only checks by hand
pub fn watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut done = None;
        loop {
            std::thread::sleep(Duration::from_secs(30));
            let choice = shared(&app).settings().updates;
            if choice != Updates::Off
                && let Ok(Some(update)) = tauri::async_runtime::block_on(newer(&app))
                && done.as_ref() != Some(&update.version)
            {
                let version = update.version.clone();
                // On Windows an install closes the app at once, so the user picks the moment
                if choice == Updates::Ask || cfg!(windows) {
                    windows::toast(
                        &app,
                        &format!("Clipekho {version} is available in Settings, under Updates"),
                    );
                } else if tauri::async_runtime::block_on(install(&app, update)).is_ok() {
                    windows::toast(&app, "Clipekho is updated. It starts next time.");
                }
                done = Some(version);
            }
            std::thread::sleep(Duration::from_secs(24 * 60 * 60));
        }
    });
}
