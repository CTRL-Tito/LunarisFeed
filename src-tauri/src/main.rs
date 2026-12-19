#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod audio;
mod db;
mod discovery;
mod feeds;
mod net;
mod opml;
mod reader;
mod translate;
mod updates;
mod webview;

use std::{fs, path::PathBuf, time::Duration};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager,
};
use tauri_plugin_opener::OpenerExt;
use tokio::sync::{Mutex, Notify, Semaphore};

#[derive(Debug, serde::Serialize)]
pub struct Error(&'static str);
impl From<&'static str> for Error {
    fn from(s: &'static str) -> Self {
        Self(s)
    }
}
impl From<std::io::Error> for Error {
    fn from(_: std::io::Error) -> Self {
        Self("storage")
    }
}
impl From<serde_json::Error> for Error {
    fn from(_: serde_json::Error) -> Self {
        Self("storage")
    }
}
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        if e.sqlite_error_code() == Some(rusqlite::ErrorCode::ConstraintViolation) {
            Self("duplicate")
        } else {
            Self("storage")
        }
    }
}
type Result<T> = std::result::Result<T, Error>;
pub struct App {
    path: PathBuf,
    cache: PathBuf,
    client: reqwest::Client,
    feeds: Semaphore,
    images: Semaphore,
    readers: Semaphore,
    write: Mutex<()>,
    sync: Mutex<()>,
    translator: Mutex<()>,
    reset: Notify,
    updates: updates::Checks,
    player: audio::Player,
}
impl App {
    fn db(&self) -> Result<rusqlite::Connection> {
        let c = rusqlite::Connection::open(&self.path)?;
        c.busy_timeout(Duration::from_secs(8))?;
        c.execute_batch(
            "PRAGMA foreign_keys=ON; PRAGMA cache_size=-1024; PRAGMA synchronous=NORMAL;",
        )?;
        Ok(c)
    }
}
fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    } else {
        // Recreate the WebView only on demand. Building on a worker avoids
        // blocking WebView2's event loop when activation came from the tray.
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            if let Ok(builder) =
                tauri::WebviewWindowBuilder::from_config(&app, &app.config().app.windows[0])
            {
                if let Ok(w) = builder.build() {
                    let _ = w.set_focus();
                }
            }
        });
    }
}
#[tauri::command]
fn external(app: AppHandle, url: String) -> Result<()> {
    let link = net::url(&url)?;
    app.opener()
        .open_url(link.as_str(), None::<&str>)
        .map_err(|_| Error("invalid"))
}
#[tauri::command]
fn finish(app: AppHandle, hide: bool) -> Result<()> {
    if hide {
        app.get_webview_window("main")
            .ok_or("invalid")?
            .destroy()
            .map_err(|_| "invalid")?;
    } else {
        app.exit(0)
    }
    Ok(())
}
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(webview::desktop())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let exe = std::env::current_exe()?;
            let portable = updates::Edition::current() == updates::Edition::Portable;
            let dir = if portable {
                exe.parent().unwrap().join("LunarisData")
            } else {
                app.path().app_local_data_dir()?
            };
            let cache = if portable {
                dir.join("images")
            } else {
                app.path().app_cache_dir()?.join("images")
            };
            fs::create_dir_all(&dir)?;
            fs::create_dir_all(&cache)?;
            if portable {
                app.asset_protocol_scope().allow_directory(&cache, false)?
            }
            let _ = reader::prune(&cache, 0);
            let state = App {
                path: dir.join("library.sqlite3"),
                cache,
                client: net::client(),
                feeds: Semaphore::new(3),
                images: Semaphore::new(2),
                readers: Semaphore::new(1),
                write: Mutex::new(()),
                sync: Mutex::new(()),
                translator: Mutex::new(()),
                reset: Notify::new(),
                updates: updates::Checks::default(),
                player: audio::Player::default(),
            };
            let c = state.db().map_err(|_| "SQLite")?;
            db::initialize(&c)?;
            let prefs = db::Prefs::load(&c).unwrap_or_default();
            app.manage(state);
            let open = MenuItem::with_id(app, "open", "Lunaris Feed", true, None::<&str>)?;
            let exit = MenuItem::with_id(
                app,
                "exit",
                match prefs.language.as_str() {
                    "en" => "Quit",
                    "es" => "Salir",
                    _ => "Sair",
                },
                true,
                None::<&str>,
            )?;
            let menu = Menu::with_items(app, &[&open, &exit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Lunaris Feed")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| {
                    if e.id().as_ref() == "open" {
                        show(app)
                    } else if e.id().as_ref() == "exit" {
                        app.exit(0)
                    }
                })
                .on_tray_icon_event(|tray, e| {
                    if matches!(
                        e,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        show(tray.app_handle())
                    }
                })
                .build(app)?;
            tauri::async_runtime::spawn(feeds::schedule(app.handle().clone()));
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                window.state::<App>().player.stop();
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.emit("closing", ());
            }
        })
        .invoke_handler(tauri::generate_handler![
            db::overview,
            db::list,
            db::change,
            feeds::sync,
            audio::play_episode,
            audio::stop_episode,
            feeds::subscribe,
            reader::read,
            reader::image,
            translate::api_key,
            translate::translate,
            updates::check_update,
            updates::build_info,
            opml::opml,
            external,
            finish
        ])
        .build(tauri::generate_context!())
        .expect("Lunaris Feed")
        .run(|_, event| {
            // A tray-only session has no windows. Explicit Quit uses code 0.
            if let tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } = event
            {
                api.prevent_exit();
            }
        });
}
