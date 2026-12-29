#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod capture;
mod commands;
mod editor;
mod images;
mod keys;
mod log;
mod menu;
mod panel;
mod paste;
mod sharing;
mod state;
mod update;
mod windows;

use tauri::{Manager, RunEvent, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

use state::Shared;

fn main() {
    let builder = tauri::Builder::default();
    #[cfg(not(target_os = "macos"))]
    let builder = builder.plugin(tauri_plugin_autostart::Builder::new().build());
    let app = builder
        .plugin(tauri_plugin_single_instance::init(|app, _, _| windows::settings(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .register_asynchronous_uri_scheme_protocol("clip", |ctx, req, reply| {
            images::serve(ctx.app_handle(), req.uri().path(), reply)
        })
        .menu(menu::app_menu)
        .on_menu_event(|app, e| menu::clicked(app, e.id().as_ref()))
        .invoke_handler(commands::all())
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let app = app.handle().clone();
            log::start(&app);
            match Shared::open(&app) {
                Ok(s) => {
                    log::settings(&s.settings());
                    app.manage(s);
                }
                Err(e) => {
                    log::note("could_not_start", &[]);
                    let a = app.clone();
                    app.dialog()
                        .message(e)
                        .title("Clipekho can't open its history")
                        .kind(MessageDialogKind::Error)
                        .show(move |_| a.exit(1));
                    return Ok(());
                }
            }
            editor::clear(&editor::folder(&app));
            windows::theme(&app, state::shared(&app).settings().theme);
            panel::create(&app)?;
            menu::tray(&app)?;
            let failed = keys::register(&app).err();
            if let Some(why) = &failed {
                log::note("shortcut_failed", &[]);
                // Without the shortcut the icon is the only way in
                menu::show_tray(&app, true);
                windows::toast(&app, why);
            }
            capture::start(&app);
            let a = app.clone();
            std::thread::spawn(move || sharing::watch(&a));
            update::watch(app.clone());
            #[cfg(debug_assertions)]
            if std::env::var_os("CLIPEKHO_SHOW").is_some() {
                panel::show(&app);
            }
            Ok(())
        })
        .on_window_event(|w, e| {
            if w.label() != panel::LABEL {
                return;
            }
            match e {
                WindowEvent::Focused(false) => panel::blurred(w.app_handle()),
                WindowEvent::Moved(_) => panel::moved(w.app_handle()),
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    panel::hide(w.app_handle());
                }
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("the app must start");

    app.run(|app, e| match e {
        RunEvent::Exit => {
            state::leave(app);
        }
        // Closing the last window must not stop the capture
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => windows::settings(app),
        _ => {
            let _ = app;
        }
    });
}
