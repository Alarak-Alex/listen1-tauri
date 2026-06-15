mod commands;
mod cookies;
mod metadata;
mod proxy;
mod shortcuts;
mod tray;
mod window;

use std::sync::Arc;
use reqwest::cookie::Jar;
use tauri::{Emitter, Listener, Manager};

pub struct AppState {
    pub proxy_port: Arc<std::sync::Mutex<u16>>,
    pub cookie_jar: Arc<Jar>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::init();

    let state = AppState {
        proxy_port: Arc::new(std::sync::Mutex::new(0)),
        cookie_jar: Arc::new(Jar::default()),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_http::init())
        .manage(state)
        .setup(|app| {
            let handle = app.handle();
            window::setup_windows(handle)?;
            tray::setup_tray(handle)?;
            shortcuts::setup_shortcuts(handle)?;

            // Share the cookie jar with the proxy (Arc<Jar>)
            let cookie_jar = handle.state::<AppState>().cookie_jar.clone();

            // Start the audio proxy server
            let proxy_port = proxy::start_proxy(handle, cookie_jar)?;
            let state = handle.state::<AppState>();
            *state.proxy_port.lock().unwrap() = proxy_port;

            // Forward lyrics from main window to floating lyrics window
            let app_handle = handle.clone();
            handle.listen("currentLyric", move |event| {
                if let Some(floating) = app_handle.get_webview_window("floating-lyrics") {
                    let _ = floating.emit("currentLyric", event.payload());
                }
            });

            let app_handle = handle.clone();
            handle.listen("currentLyricTrans", move |event| {
                if let Some(floating) = app_handle.get_webview_window("floating-lyrics") {
                    let _ = floating.emit("currentLyricTrans", event.payload());
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_proxy_port,
            commands::window_control,
            commands::read_audio_tags,
            commands::get_cookie,
            commands::set_cookie,
            commands::remove_cookie,
            commands::open_url,
            commands::float_window_moving,
            commands::get_proxy_config,
            commands::set_proxy_config,
            commands::http_request,
            commands::forward_event,
            commands::store_cookies,
            commands::capture_login_cookies,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
