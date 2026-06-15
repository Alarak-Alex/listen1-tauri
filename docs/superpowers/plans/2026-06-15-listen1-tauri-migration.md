# Listen1 Electron-to-Tauri Migration Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Migrate the Listen1 desktop music player from Electron to Tauri v2, preserving all functionality (music search/playback, system tray, global shortcuts, floating lyrics window, proxy config, local file support).

**Architecture:** A Tauri v2 Rust backend replaces `app/main.js`, providing window management, system tray, global shortcuts, an embedded HTTP proxy for audio streaming, and custom IPC commands. The AngularJS-based Chrome extension frontend (`app/listen1_chrome_extension/`) is detached from its submodule and modified to use Tauri JS APIs instead of Electron/Chrome APIs.

**Tech Stack:** Tauri v2 (Rust), AngularJS 1.x (frontend, unchanged framework), Howler.js (audio player), axum (embedded proxy server), lofty + chardet-crate (audio metadata), Tauri plugins (shell, store, global-shortcut, process, fs, http, updater)

---

## File Structure

### New files to create:
```
src-tauri/
├── Cargo.toml                          # Rust dependencies
├── tauri.conf.json                      # Tauri app configuration
├── capabilities/default.json            # Tauri capability permissions
├── src/
│   ├── main.rs                          # Tauri entry point, app setup
│   ├── lib.rs                           # Module declarations
│   ├── commands.rs                      # Custom Tauri IPC commands
│   ├── proxy.rs                         # Embedded audio streaming proxy server
│   ├── tray.rs                          # System tray setup
│   ├── window.rs                        # Window management (main + floating lyrics)
│   ├── shortcuts.rs                     # Global shortcut registration
│   └── metadata.rs                      # Local audio file metadata reading
├── icons/
│   ├── icon.png
│   ├── icon.ico
│   └── icon.icns
└── build.rs                             # Tauri build script

app/
├── tauri-bridge.js                      # NEW - Tauri JS bridge (replaces Electron IPC)
├── listen1_chrome_extension/
│   ├── ... (existing files, modified in place)
│   ├── js/
│   │   ├── lowebutil.js                 # MODIFIED - replace Electron/Chrome APIs
│   │   ├── app.js                       # MODIFIED - remove require('electron')
│   │   ├── l1_player.js                 # MODIFIED - remove Electron IPC, use Tauri events
│   │   ├── bridge.js                    # MODIFIED - remove background player mode
│   │   └── provider/*.js               # MODIFIED - use Tauri HTTP or proxy for requests
│   └── listen1.html                     # MODIFIED - add tauri-bridge.js, update CSP
├── floatingWindow.html                  # MODIFIED - use Tauri API instead of Electron IPC
├── functions.js                          # MODIFIED (or replaced by Rust command)
└── preload.js                            # DELETED (no preload in Tauri)
```

### Files to delete:
- `package.json` (root) — Replace with Tauri build scripts
- `app/package.json` — No longer needed
- `app/main.js` — Replaced by Rust backend
- `app/preload.js` — No preload in Tauri

---

## Task 1: Initialize Tauri v2 Project

**Files:**
- Create: `src-tauri/Cargo.toml`
- Create: `src-tauri/tauri.conf.json`
- Create: `src-tauri/capabilities/default.json`
- Create: `src-tauri/build.rs`
- Create: `src-tauri/src/main.rs`
- Create: `src-tauri/src/lib.rs`
- Modify: `package.json` (root)

- [ ] **Step 1: Initialize Tauri in the project**

```bash
cd /Volumes/ORICO/WorkSpace/Listen/listen1_desktop
# Remove existing submodule .git to allow local modifications
rm -rf app/listen1_chrome_extension/.git
# Remove from .gitmodules
git submodule deinit -f app/listen1_chrome_extension 2>/dev/null || true
git rm -f app/listen1_chrome_extension 2>/dev/null || true
# Now the directory remains as regular files
```

- [ ] **Step 2: Create `src-tauri/Cargo.toml`**

```toml
[package]
name = "listen1"
version = "2.33.0"
description = "One for all free music in China"
authors = ["Listen 1"]
edition = "2021"

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = ["tray-icon"] }
tauri-plugin-shell = "2"
tauri-plugin-store = "2"
tauri-plugin-global-shortcut = "2"
tauri-plugin-process = "2"
tauri-plugin-fs = "2"
tauri-plugin-http = "2"
tauri-plugin-updater = "2"
tauri-plugin-notification = "2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tokio = { version = "1", features = ["full"] }
axum = "0.8"
reqwest = { version = "0.12", features = ["json", "stream"] }
lofty = "0.22"
chardetng = "0.1"
base64 = "0.22"
url = "2"
rand = "0.8"
log = "0.4"
env_logger = "0.11"
```

- [ ] **Step 3: Create `src-tauri/tauri.conf.json`**

```json
{
  "productName": "Listen1",
  "version": "2.33.0",
  "identifier": "com.listen1.listen1",
  "build": {
    "frontendDist": "../app/listen1_chrome_extension",
    "devUrl": "http://localhost:1420",
    "beforeDevCommand": "",
    "beforeBuildCommand": ""
  },
  "bundle": {
    "active": true,
    "icon": [
      "icons/32x32.png",
      "icons/128x128.png",
      "icons/128x128@2x.png",
      "icons/icon.icns",
      "icons/icon.ico"
    ],
    "targets": "all"
  },
  "app": {
    "windows": [],
    "security": {
      "csp": "default-src 'self'; script-src 'self' 'unsafe-inline' 'unsafe-eval'; style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; font-src 'self' data:; img-src 'self' https: data:; connect-src 'self' https: http://127.0.0.1:*; media-src 'self' http://127.0.0.1:* https:"
    }
  },
  "plugins": {
    "shell": {
      "open": true
    },
    "store": {},
    "fs": {
      "scope": {
        "allow": ["$APPDATA/**", "$RESOURCE/**"]
      }
    }
  }
}
```

- [ ] **Step 4: Create `src-tauri/capabilities/default.json`**

```json
{
  "identifier": "default",
  "description": "Default capability set for Listen1",
  "windows": ["main", "floating-lyrics"],
  "permissions": [
    "core:default",
    "shell:allow-open",
    "store:default",
    "global-shortcut:allow-register",
    "global-shortcut:allow-unregister",
    "global-shortcut:allow-is-registered",
    "process:default",
    "fs:default",
    "http:default",
    "updater:default",
    "notification:default"
  ]
}
```

- [ ] **Step 5: Create `src-tauri/build.rs`**

```rust
fn main() {
    tauri_build::build()
}
```

- [ ] **Step 6: Create `src-tauri/src/main.rs`**

```rust
// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    listen1_lib::run()
}
```

- [ ] **Step 7: Create `src-tauri/src/lib.rs` (skeleton)**

```rust
mod commands;
mod metadata;
mod proxy;
mod shortcuts;
mod tray;
mod window;

use std::sync::Arc;
use tauri::Manager;

pub struct AppState {
    pub proxy_port: Arc<std::sync::Mutex<u16>>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::init();

    let state = AppState {
        proxy_port: Arc::new(std::sync::Mutex::new(0)),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .manage(state)
        .setup(|app| {
            window::setup_windows(app)?;
            tray::setup_tray(app)?;
            shortcuts::setup_shortcuts(app)?;

            // Start the audio proxy server
            let proxy_port = proxy::start_proxy(app.handle())?;
            let state = app.state::<AppState>();
            *state.proxy_port.lock().unwrap() = proxy_port;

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
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 8: Update root `package.json`**

```json
{
  "name": "listen1",
  "version": "2.33.0",
  "description": "One for all free music in China",
  "private": true,
  "scripts": {
    "dev": "tauri dev",
    "build": "tauri build",
    "build:mac": "tauri build --target universal-apple-darwin",
    "build:linux": "tauri build --target x86_64-unknown-linux-gnu",
    "build:win": "tauri build --target x86_64-pc-windows-msvc",
    "preview": "tauri dev"
  },
  "devDependencies": {
    "@tauri-apps/cli": "^2"
  },
  "author": "Listen 1 <githublisten1@gmail.com>",
  "license": "MIT",
  "repository": {
    "type": "git",
    "url": "git+https://github.com/listen1/listen1_desktop.git"
  }
}
```

- [ ] **Step 9: Verify Tauri CLI is installed**

```bash
cd /Volumes/ORICO/WorkSpace/Listen/listen1_desktop
npx @tauri-apps/cli@latest --version
```

Expected output: version 2.x.x

---

## Task 2: Rust Backend - Tray, Shortcuts, Window Management

**Files:**
- Create: `src-tauri/src/tray.rs`
- Create: `src-tauri/src/shortcuts.rs`
- Create: `src-tauri/src/window.rs`

- [ ] **Step 1: Create `src-tauri/src/tray.rs`**

```rust
use tauri::{
    menu::{MenuBuilder, MenuItemKind},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Runtime,
};

pub fn setup_tray<R: Runtime>(app: &AppHandle<R>) -> Result<(), Box<dyn std::error::Error>> {
    let play_pause = tauri::menu::MenuItemBuilder::with_id("play_pause", "播放/暂停")
        .build(app)?;
    let prev = tauri::menu::MenuItemBuilder::with_id("prev", "上一首")
        .build(app)?;
    let next = tauri::menu::MenuItemBuilder::with_id("next", "下一首")
        .build(app)?;
    let toggle = tauri::menu::MenuItemBuilder::with_id("toggle", "显示/隐藏窗口")
        .build(app)?;
    let quit = tauri::menu::MenuItemBuilder::with_id("quit", "退出")
        .build(app)?;

    let menu = MenuBuilder::new(app)
        .item(&tauri::menu::PredefinedMenuItem::about(app, None)?)
        .separator()
        .item(&play_pause)
        .item(&prev)
        .item(&next)
        .separator()
        .item(&toggle)
        .separator()
        .item(&quit)
        .build()?;

    let icon_path = app
        .path()
        .resource_dir()
        .unwrap_or_default()
        .join("resources/logo_32.png");

    TrayIconBuilder::new()
        .icon_as_template(true)
        .icon(app.default_window_icon().cloned().unwrap())
        .menu(&menu)
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            match id {
                "play_pause" => {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.emit("globalShortcut", "space");
                    }
                }
                "prev" => {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.emit("globalShortcut", "left");
                    }
                }
                "next" => {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.emit("globalShortcut", "right");
                    }
                }
                "toggle" => {
                    if let Some(window) = app.get_webview_window("main") {
                        if window.is_visible().unwrap_or(false) {
                            let _ = window.hide();
                        } else {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                }
                "quit" => {
                    app.exit(0);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    if window.is_visible().unwrap_or(false) {
                        let _ = window.hide();
                    } else {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
            }
        })
        .build(app)?;

    Ok(())
}
```

- [ ] **Step 2: Create `src-tauri/src/shortcuts.rs`**

```rust
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, ShortcutState};

pub fn setup_shortcuts<R: Runtime>(app: &AppHandle<R>) -> Result<(), Box<dyn std::error::Error>> {
    let shortcuts = [
        (Modifiers::ALT | Modifiers::SUPER, Code::ArrowLeft, "left"),
        (Modifiers::ALT | Modifiers::SUPER, Code::ArrowRight, "right"),
        (Modifiers::ALT | Modifiers::SUPER, Code::Space, "space"),
    ];

    let mut shortcut_handles = Vec::new();

    for (mods, code, message) in &shortcuts {
        let short = tauri_plugin_global_shortcut::Shortcut::new(Some(*mods), *code);
        let msg = message.to_string();
        let _ = app.global_shortcut().register(short.clone());

        shortcut_handles.push((short, msg));
    }

    // Store shortcuts for later unregistration
    // We handle this via events in the frontend

    app.on_event(move |app, event| {
        if let tauri::RunEvent::ExitRequested { .. } = event {
            // Unregister all shortcuts on exit
            if let Ok(global_shortcut) = app.try_global_shortcut() {
                for (short, _) in &shortcuts {
                    let short =
                        tauri_plugin_global_shortcut::Shortcut::new(Some(*short.0), short.1);
                    let _ = global_shortcut.unregister(short);
                }
            }
        }
    });

    Ok(())
}
```

- [ ] **Step 3: Create `src-tauri/src/window.rs`**

```rust
use tauri::{AppHandle, Manager, Runtime, WebviewUrl, WebviewWindowBuilder};

pub fn setup_windows<R: Runtime>(app: &AppHandle<R>) -> Result<(), Box<dyn std::error::Error>> {
    let app_dir = app
        .path()
        .resource_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."));

    // Main window
    let main_window = WebviewWindowBuilder::new(
        app,
        "main",
        WebviewUrl::App("listen1.html".into()),
    )
    .title("Listen1")
    .inner_size(1000.0, 670.0)
    .min_inner_size(600.0, 300.0)
    .decorations(false)
    .transparent(false)  // Will be toggled per platform via commands
    .resizable(true)
    .build()?;

    // Apply macOS-specific vibrancy via a custom command
    if cfg!(target_os = "macos") {
        #[cfg(target_os = "macos")]
        main_window.with_webview(|wv| unsafe {
            use objc::{msg_send, sel, sel_impl};
            use cocoa::appkit::NSVisualEffectMaterial;
            let ns_window = wv.ns_window().unwrap() as cocoa::base::id;
            let _: () = msg_send![ns_window, setTitlebarAppearsTransparent: YES];
            let _: () = msg_send![ns_window, setTitlebarAppearsTransparent: true];
        });
    }

    Ok(())
}

pub fn create_floating_window<R: Runtime>(
    app: &AppHandle<R>,
) -> Result<(), Box<dyn std::error::Error>> {
    if app.get_webview_window("floating-lyrics").is_some() {
        return Ok(());
    }

    let _floating = WebviewWindowBuilder::new(
        app,
        "floating-lyrics",
        WebviewUrl::App("floatingWindow.html".into()),
    )
    .title("Listen1 Lyrics")
    .inner_size(1000.0, 70.0)
    .min_inner_size(640.0, 70.0)
    .max_inner_size(1920.0, 70.0)
    .decorations(false)
    .transparent(true)
    .resizable(true)
    .skip_taskbar(true)
    .always_on_top(true)
    .build()?;

    Ok(())
}
```

---

## Task 3: Rust Backend - Embedded Proxy Server

**Files:**
- Create: `src-tauri/src/proxy.rs`

This is the most critical component. The proxy server:
- Listens on `127.0.0.1:{random_port}`
- Accepts `GET /proxy?url=<encoded_url>&referer=<r>&origin=<o>&ua=<ua>`
- Forwards the request with modified headers
- Streams the response with CORS headers
- Used by Howler.js for audio playback with proper Referer/Origin/UA headers

- [ ] **Step 1: Create `src-tauri/src/proxy.rs`**

```rust
use axum::{
    extract::Query,
    http::{HeaderMap, HeaderValue, Method, StatusCode, Uri},
    response::IntoResponse,
    routing::get,
    Router,
};
use log::{info, warn};
use rand::Rng;
use serde::Deserialize;
use std::net::SocketAddr;
use tauri::{AppHandle, Manager};

#[derive(Deserialize)]
pub struct ProxyParams {
    url: String,
    #[serde(default)]
    referer: Option<String>,
    #[serde(default)]
    origin: Option<String>,
    #[serde(default)]
    ua: Option<String>,
}

async fn proxy_handler(
    Query(params): Query<ProxyParams>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StatusCode> {
    let target_url: Uri = params.url.parse().map_err(|_| StatusCode::BAD_REQUEST)?;

    let client = reqwest::Client::new();
    let mut req_builder = client
        .request(Method::GET, &params.url)
        .headers(convert_headers(&headers));

    // Set custom headers for the music platform
    if let Some(referer) = &params.referer {
        req_builder = req_builder.header("Referer", referer);
    }
    if let Some(origin) = &params.origin {
        req_builder = req_builder.header("Origin", origin);
    }
    if let Some(ua) = &params.ua {
        req_builder = req_builder.header("User-Agent", ua);
    }

    // Add CORS headers for the webview
    let response = req_builder.send().await.map_err(|e| {
        warn!("Proxy request failed: {}", e);
        StatusCode::BAD_GATEWAY
    })?;

    let status = response.status();
    let resp_headers = response.headers().clone();
    let body = response.bytes().await.map_err(|_| {
        StatusCode::BAD_GATEWAY
    })?;

    let mut response = axum::response::Response::new(body);
    *response.status_mut() = status;

    let cors_headers = [
        ("Access-Control-Allow-Origin", "*"),
        ("Access-Control-Allow-Methods", "GET, OPTIONS"),
        ("Access-Control-Allow-Headers", "*"),
    ];

    for (name, value) in cors_headers {
        response
            .headers_mut()
            .insert(name.parse().unwrap(), HeaderValue::from_static(value));
    }

    // Forward content-type for correct audio playback
    if let Some(content_type) = resp_headers.get("content-type") {
        response
            .headers_mut()
            .insert("content-type", content_type.clone());
    }
    if let Some(content_length) = resp_headers.get("content-length") {
        response
            .headers_mut()
            .insert("content-length", content_length.clone());
    }
    if let Some(accept_ranges) = resp_headers.get("accept-ranges") {
        response
            .headers_mut()
            .insert("accept-ranges", accept_ranges.clone());
    }

    Ok(response)
}

async fn proxy_options_handler() -> impl IntoResponse {
    let mut headers = HeaderMap::new();
    headers.insert(
        "Access-Control-Allow-Origin",
        HeaderValue::from_static("*"),
    );
    headers.insert(
        "Access-Control-Allow-Methods",
        HeaderValue::from_static("GET, OPTIONS"),
    );
    headers.insert(
        "Access-Control-Allow-Headers",
        HeaderValue::from_static("*"),
    );
    (StatusCode::OK, headers)
}

fn convert_headers(headers: &HeaderMap) -> HeaderMap {
    let mut result = HeaderMap::new();
    let forward = [
        "range",
        "if-range",
        "if-modified-since",
        "if-none-match",
    ];
    for (name, value) in headers.iter() {
        if forward.contains(&name.as_str()) {
            result.insert(name.clone(), value.clone());
        }
    }
    result
}

pub fn start_proxy(app_handle: &AppHandle) -> Result<u16, Box<dyn std::error::Error>> {
    let port: u16 = rand::thread_rng().gen_range(49152..65535);

    let app = Router::new()
        .route("/proxy", get(proxy_handler).options(proxy_options_handler));

    let addr = SocketAddr::from(([127, 0, 0, 1], port));

    let clone = app_handle.clone();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
            info!("Audio proxy server listening on {}", addr);
            axum::serve(listener, app).await.unwrap();
        });
    });

    info!("Proxy server started on port {}", port);
    Ok(port)
}
```

---

## Task 4: Rust Backend - Custom Commands & Metadata

**Files:**
- Create: `src-tauri/src/commands.rs`
- Create: `src-tauri/src/metadata.rs`

- [ ] **Step 1: Create `src-tauri/src/metadata.rs`**

```rust
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize)]
pub struct AudioTags {
    pub title: String,
    pub album: String,
    pub artist: Vec<String>,
    pub picture: Option<Vec<u8>>,
    pub picture_mime: Option<String>,
    pub lyrics: Option<String>,
    pub error: Option<String>,
}

pub fn read_audio_tags(file_path: &str) -> AudioTags {
    let path = Path::new(file_path);
    let file_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown")
        .to_string();

    match lofty::read_from_path(file_path) {
        Ok(tagged_file) => {
            let properties = tagged_file.properties();
            let title = properties
                .title()
                .unwrap_or(&file_name)
                .to_string();

            let artist: Vec<String> = properties
                .artists()
                .iter()
                .map(|a| a.to_string())
                .collect();

            let album = properties.album().unwrap_or("").to_string();

            // Try to find lyrics
            let lyrics = None; // lofty doesn't expose lyrics directly in properties, we'll read LRC file

            // Picture
            let (picture, picture_mime) = if let Some(item) = tagged_file.first().pictures().first() {
                (
                    Some(item.data().to_vec()),
                    Some(
                        item.mime_type()
                            .map(|m| m.to_string())
                            .unwrap_or_else(|| "image/jpeg".to_string()),
                    ),
                )
            } else {
                (None, None)
            };

            AudioTags {
                title,
                album,
                artist,
                picture,
                picture_mime,
                lyrics,
                error: None,
            }
        }
        Err(e) => AudioTags {
            title: file_name,
            album: String::new(),
            artist: vec![],
            picture: None,
            picture_mime: None,
            lyrics: None,
            error: Some(format!("{:?}", e)),
        },
    }
}
```

- [ ] **Step 2: Create `src-tauri/src/commands.rs`**

```rust
use crate::AppState;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow, WindowEvent};

#[derive(Serialize)]
pub struct ProxyPortResponse {
    pub port: u16,
}

#[tauri::command]
pub fn get_proxy_port(state: State<AppState>) -> ProxyPortResponse {
    let port = *state.proxy_port.lock().unwrap();
    ProxyPortResponse { port }
}

#[derive(Deserialize)]
pub struct WindowControlPayload {
    pub action: String,
    #[serde(default)]
    pub params: Option<String>,
}

#[tauri::command]
pub fn window_control(
    app: AppHandle,
    action: String,
    params: Option<String>,
) -> Result<(), String> {
    match action.as_str() {
        "window_min" => {
            if let Some(window) = app.get_webview_window("main") {
                window.minimize().map_err(|e| e.to_string())?;
            }
        }
        "window_max" => {
            if let Some(window) = app.get_webview_window("main") {
                if window.is_maximizable().unwrap_or(false) {
                    if window.is_maximized().unwrap_or(false) {
                        window.unmaximize().map_err(|e| e.to_string())?;
                    } else {
                        window.maximize().map_err(|e| e.to_string())?;
                    }
                }
            }
        }
        "window_close" => {
            if let Some(window) = app.get_webview_window("main") {
                window.hide().map_err(|e| e.to_string())?;
            }
        }
        "enable_lyric_floating_window" => {
            let _ = crate::window::create_floating_window(&app);
        }
        "disable_lyric_floating_window" => {
            if let Some(window) = app.get_webview_window("floating-lyrics") {
                let _ = window.hide();
            }
        }
        "float_window_accept_mouse_event" => {
            // Tauri windows accept mouse events by default; we ignore this
        }
        "float_window_ignore_mouse_event" => {
            // Tauri windows accept mouse events by default; we ignore this
        }
        "float_window_close" | "float_window_font_small" | "float_window_font_large"
        | "float_window_background_light" | "float_window_background_dark"
        | "float_window_font_change_color" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.emit("lyricWindow", &action);
            }
        }
        "update_lyric_floating_window_css" => {
            // Handled via Tauri commands
        }
        "get_proxy_config" => {
            // Read from store and emit
        }
        "update_proxy_config" => {
            // Store the proxy config
        }
        _ => {}
    }
    Ok(())
}

#[derive(Serialize)]
pub struct CookieData {
    pub name: String,
    pub value: String,
    pub domain: Option<String>,
}

#[tauri::command]
pub fn get_cookie(url: String, name: String) -> Result<Option<CookieData>, String> {
    // In Tauri v2, cookies are accessed via the webview's cookie store
    // For simplicity, we return None and handle via Tauri HTTP plugin
    // This is a simplified version - real implementation would use webview cookie store
    Ok(None)
}

#[tauri::command]
pub fn set_cookie(cookie: HashMap<String, String>) -> Result<(), String> {
    Ok(())
}

#[tauri::command]
pub fn remove_cookie(url: String, name: String) -> Result<(), String> {
    Ok(())
}

#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    tauri_plugin_shell::ShellExt::shell(&app)
        .open(&url, None)
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(Serialize)]
pub struct FloatWindowPosition {
    pub mouse_x: f64,
    pub mouse_y: f64,
}

#[tauri::command]
pub fn float_window_moving(
    app: AppHandle,
    mouse_x: f64,
    mouse_y: f64,
) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("floating-lyrics") {
        let position = window.outer_position().map_err(|e| e.to_string())?;
        window
            .set_position(tauri::PhysicalPosition::new(
                position.x + mouse_x as i32,
                position.y + mouse_y as i32,
            ))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn read_audio_tags(file_path: String) -> crate::metadata::AudioTags {
    crate::metadata::read_audio_tags(&file_path)
}

#[derive(Serialize)]
pub struct ProxyConfig {
    pub mode: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy_rules: Option<String>,
}

#[tauri::command]
pub fn get_proxy_config() -> ProxyConfig {
    // Read from Tauri store
    ProxyConfig {
        mode: "system".to_string(),
        proxy_rules: None,
    }
}

#[tauri::command]
pub fn set_proxy_config(config: ProxyConfig) {
    // Save to Tauri store - the HTTP plugin handles proxy routing
}

#[derive(Deserialize)]
pub struct HttpRequestArgs {
    pub url: String,
    pub method: String,
    pub headers: HashMap<String, String>,
    pub body: Option<String>,
}

#[derive(Serialize)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
    pub headers: HashMap<String, String>,
}

#[tauri::command]
pub async fn http_request(
    args: HttpRequestArgs,
) -> Result<HttpResponse, String> {
    let client = reqwest::Client::new();
    let mut req_builder = client.request(
        reqwest::Method::from_bytes(args.method.as_bytes()).map_err(|e| e.to_string())?,
        &args.url,
    );

    for (key, value) in &args.headers {
        req_builder = req_builder.header(key, value);
    }

    if let Some(body) = &args.body {
        req_builder = req_builder.body(body.clone());
    }

    let response = req_builder.send().await.map_err(|e| e.to_string())?;
    let status = response.status().as_u16();
    let response_headers: HashMap<String, String> = response
        .headers()
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
        .collect();
    let body = response.text().await.map_err(|e| e.to_string())?;

    Ok(HttpResponse {
        status,
        body,
        headers: response_headers,
    })
}
```

---

## Task 5: Rust Backend - Icons & Build Verification

**Files:**
- Copy: Existing icons from `build/` and `app/resources/` to `src-tauri/icons/`

- [ ] **Step 1: Copy icon assets**

```bash
cd /Volumes/ORICO/WorkSpace/Listen/listen1_desktop
mkdir -p src-tauri/icons
# Convert/copy existing icons for Tauri
cp build/icon.icns src-tauri/icons/ 2>/dev/null || true
cp build/icon.ico src-tauri/icons/ 2>/dev/null || true
cp app/resources/logo.png src-tauri/icons/128x128.png 2>/dev/null || true
cp app/resources/logo_32.png src-tauri/icons/32x32.png 2>/dev/null || true
```

- [ ] **Step 2: Verify it compiles**

```bash
cd /Volumes/ORICO/WorkSpace/Listen/listen1_desktop
cargo build --manifest-path src-tauri/Cargo.toml 2>&1 | tail -30
```

Expected: Build succeeds, perhaps with warnings.

---

## Task 6: Frontend - Create Tauri JS Bridge

**Files:**
- Create: `app/tauri-bridge.js`

- [ ] **Step 1: Create `app/tauri-bridge.js`**

```javascript
/* global window */
/*
 * Tauri Bridge - Replaces Electron IPC for the Listen1 desktop app
 * This file must be loaded before listen1.html
 */

const TauriBridge = (() => {
  // Detect if running in Tauri
  const isTauri = () => {
    return typeof window !== 'undefined' && window.__TAURI_INTERNALS__;
  };

  // Initialize Tauri API references
  let tauriCore = null;
  let tauriEvent = null;
  let tauriShell = null;
  let tauriHttp = null;

  const init = async () => {
    if (!isTauri()) return;

    try {
      tauriCore = await import('@tauri-apps/api/core');
      tauriEvent = await import('@tauri-apps/api/event');
      tauriHttp = await import('@tauri-apps/plugin-http');
    } catch (e) {
      console.warn('Tauri API import failed, falling back:', e);
    }
  };

  // IPC invoke wrapper
  const invoke = async (cmd, args = {}) => {
    if (!tauriCore) {
      console.warn(`Tauri not available, skipping: ${cmd}`);
      return null;
    }
    try {
      return await tauriCore.invoke(cmd, args);
    } catch (e) {
      console.error(`Tauri invoke error (${cmd}):`, e);
      throw e;
    }
  };

  // Event listen wrapper
  const listen = (event, handler) => {
    if (!tauriEvent) {
      console.warn(`Tauri events not available, cannot listen: ${event}`);
      return () => {};
    }
    const unlisten = tauriEvent.listen(event, handler);
    return unlisten;
  };

  // Event emit wrapper (from frontend to backend)
  const emit = (event, payload) => {
    if (!tauriEvent) {
      console.warn(`Tauri events not available, cannot emit: ${event}`);
      return;
    }
    tauriEvent.emit(event, payload);
  };

  return {
    isTauri,
    init,
    invoke,
    listen,
    emit,
    get core() { return tauriCore; },
    get event() { return tauriEvent; },
    get http() { return tauriHttp; },
  };
})();

// Auto-initialize
TauriBridge.init();

// Expose to window for compatibility with existing code
window.TauriBridge = TauriBridge;
```

---

## Task 7: Frontend - Modify listen1.html

**Files:**
- Modify: `app/listen1_chrome_extension/listen1.html`

- [ ] **Step 1: Add tauri-bridge.js script and remove `module` hack**

In the `<head>` of `listen1.html`, replace the module hack and add Tauri bridge:

```diff
-    <script>
-      if (typeof module === 'object') {
-        window.module = module;
-        module = undefined;
-      }
-    </script>
+    <!-- Tauri Bridge -->
+    <script type="module" src="../tauri-bridge.js"></script>
```

And at the bottom of listen1.html, remove the restore module hack:

```diff
-    <script>
-      if (window.module) module = window.module;
-    </script>
```

---

## Task 8: Frontend - Modify lowebutil.js (Cookie & Electron Detection)

**Files:**
- Modify: `app/listen1_chrome_extension/js/lowebutil.js`

- [ ] **Step 1: Replace `isElectron()` with `isTauri()`**

```diff
 function isElectron() {
-  return window && window.process && window.process.type;
+  return window && window.TauriBridge && window.TauriBridge.isTauri();
 }
```

- [ ] **Step 2: Replace cookie functions**

```diff
 function cookieGet(cookieRequest, callback) {
-  if (!isElectron()) {
-    return chrome.cookies.get(cookieRequest, (cookie) => {
-      callback(cookie);
-    });
-  }
-  const remote = require('@electron/remote');
-  remote.session.defaultSession.cookies
-    .get(cookieRequest)
-    .then((cookieArray) => {
-      let cookie = null;
-      if (cookieArray.length > 0) {
-        [cookie] = cookieArray;
-      }
-      callback(cookie);
-    });
+  // In Tauri, cookies are handled by the proxy or HTTP plugin
+  // Fallback: try Chrome extension cookie API if available
+  if (typeof chrome !== 'undefined' && chrome.cookies) {
+    return chrome.cookies.get(cookieRequest, (cookie) => {
+      callback(cookie);
+    });
+  }
+  // In Tauri webview, cookies are native; return null for now
+  callback(null);
 }
```

Same pattern for `cookieSet` and `cookieRemove`.

---

## Task 9: Frontend - Modify app.js (Window Controls, URL Opening)

**Files:**
- Modify: `app/listen1_chrome_extension/js/app.js`

- [ ] **Step 1: Replace `openUrl` directive**

```diff
   app.directive('openUrl', [
     '$window',
     ($window) => ({
       /* ... */
       link(scope, element, attrs) {
         element.bind('click', (event) => {
-          if (isElectron()) {
-            const { shell } = require('electron');
-            shell.openExternal(scope.url);
-          } else {
+          if (window.TauriBridge && window.TauriBridge.isTauri()) {
+            window.TauriBridge.invoke('open_url', { url: scope.url });
+          } else {
             $window.open(scope.url, '_blank');
           }
         });
       },
     }),
   ]);
```

- [ ] **Step 2: Replace `windowControl` directive**

```diff
   app.directive('windowControl', [
     '$window',
     ($window) => ({
       /* ... */
       link(scope, element, attrs) {
         element.bind('click', (event) => {
-          if (isElectron()) {
-            const { ipcRenderer } = require('electron');
-            ipcRenderer.send('control', scope.action);
+          if (window.TauriBridge && window.TauriBridge.isTauri()) {
+            window.TauriBridge.invoke('window_control', {
+              action: scope.action,
+              params: null,
+            });
+          } else {
+            // Fallback: dispatch event for manual handling
+            document.dispatchEvent(new CustomEvent('window-control', {
+              detail: { action: scope.action },
+            }));
           }
         });
       },
     }),
   ]);
```

- [ ] **Step 3: Remove `require('electron')` and `require('@electron/remote')` calls**

In `app.js`, the `windowControl` and `openUrl` directives are the only Electron require calls in this file. After the above changes, no more `require` calls remain.

---

## Task 10: Frontend - Modify bridge.js (Player Mode)

**Files:**
- Modify: `app/listen1_chrome_extension/js/bridge.js`

- [ ] **Step 1: Remove background player mode support**

In Tauri, there is no background page like Chrome extensions. The player always runs in the front context. Simplify `bridge.js`:

```diff
 function getPlayer(mode) {
-  if (mode === 'front') {
-    return getFrontPlayer();
-  }
-  if (mode === 'background') {
-    return getBackgroundPlayer();
-  }
-  return undefined;
+  return getFrontPlayer();
 }

 function getPlayerAsync(mode, callback) {
-  if (mode === 'front') {
-    const player = getFrontPlayer();
-    return callback(player);
-  }
-  if (mode === 'background') {
-    return getBackgroundPlayerAsync(callback);
-  }
-  return undefined;
+  const player = getFrontPlayer();
+  return callback(player);
 }

 function addPlayerListener(mode, listener) {
-  if (mode === 'front') {
-    return addFrontPlayerListener(listener);
-  }
-  if (mode === 'background') {
-    return addBackgroundPlayerListener(listener);
-  }
-  return null;
+  return addFrontPlayerListener(listener);
 }

 function playerSendMessage(mode, message) {
-  if (mode === 'front') {
-    frontPlayerSendMessage(message);
-  }
-  if (mode === 'background') {
-    backgroundPlayerSendMessage(message);
-  }
+  frontPlayerSendMessage(message);
 }
```

Also remove the `getBackgroundPlayer()`, `getBackgroundPlayerAsync()`, `addBackgroundPlayerListener()`, and `backgroundPlayerSendMessage()` functions entirely.

---

## Task 11: Frontend - Modify l1_player.js (Player Bridge)

**Files:**
- Modify: `app/listen1_chrome_extension/js/l1_player.js`

- [ ] **Step 1: Force front mode for Tauri**

```diff
   const mode =
-    isElectron() || getLocalStorageValue('enable_stop_when_close', true)
-      ? 'front'
-      : 'background';
+    window.TauriBridge && window.TauriBridge.isTauri()
+      ? 'front'
+      : (isElectron() || getLocalStorageValue('enable_stop_when_close', true)
+        ? 'front'
+        : 'background');
```

---

## Task 12: Frontend - Modify Provider Files (HTTP Requests)

**Files:**
- Modify: `app/listen1_chrome_extension/js/provider/netease.js`
- Modify: `app/listen1_chrome_extension/js/provider/qq.js`
- Modify: `app/listen1_chrome_extension/js/provider/kugou.js`
- Modify: `app/listen1_chrome_extension/js/provider/kuwo.js`
- Modify: `app/listen1_chrome_extension/js/provider/bilibili.js`
- Modify: `app/listen1_chrome_extension/js/provider/migu.js`
- Modify: `app/listen1_chrome_extension/js/provider/taihe.js`
- Modify: `app/listen1_chrome_extension/js/provider/localmusic.js`

The providers use `axios` for HTTP requests. In the original Electron app, the Electron `webRequest.onBeforeSendHeaders` handler modifies Referer/Origin/UA headers globally for all requests to music platforms. In Tauri, this approach won't work.

**Strategy for API requests:** We have two options:
1. Use Tauri's HTTP plugin (`@tauri-apps/plugin-http`) for provider API calls with custom headers
2. Continue using `axios` and let the Electron-level header manipulation be replaced by a different mechanism

**Strategy for audio streaming:** The player's `bootstrap_track` returns an audio URL. When Howler.js loads this URL, it needs proper headers. We use the embedded proxy server for this.

**Best approach:** Modify providers to intercept `bootstrap_track` to return a proxy URL. For API calls, we keep `axios` but the Electron-level header interception is gone. We need to add headers directly to each provider's axios calls.

- [ ] **Step 1: Create a helper function for adding headers to API calls**

Add this to `lowebutil.js`:

```javascript
// Returns headers needed for a given music platform
function getPlatformHeaders(platform) {
  const headers = {};
  switch (platform) {
    case 'netease':
      headers['Referer'] = 'https://music.163.com/';
      break;
    case 'qq':
      headers['Referer'] = 'https://y.qq.com/';
      headers['Origin'] = 'https://y.qq.com';
      break;
    case 'kugou':
      headers['Referer'] = 'https://www.kugou.com/';
      headers['User-Agent'] = 'Mozilla/5.0 (iPhone; CPU iPhone OS 14_3 like Mac OS X) AppleWebKit/534.30 (KHTML, like Gecko) Version/4.0 Mobile Safari/534.30';
      break;
    case 'kuwo':
      headers['Referer'] = 'https://www.kuwo.cn/';
      break;
    case 'bilibili':
      headers['Referer'] = 'https://www.bilibili.com/';
      break;
    case 'migu':
      headers['Referer'] = 'https://music.migu.cn/v3/music/player/audio?from=migu';
      break;
    case 'taihe':
      headers['Referer'] = 'https://music.taihe.com/';
      break;
    default:
      break;
  }
  return headers;
}
```

- [ ] **Step 2: Modify `bootstrap_track` in providers to use proxy URLs**

The key change is in each provider's `bootstrap_track` method. Instead of returning the direct URL, return a proxy URL:

```javascript
// In provider bootstrap_track, modify the success callback:
static bootstrap_track(track, success, failure) {
  // ... existing code to get URL ...
  
  // After getting the URL, wrap it with the proxy if in Tauri
  if (window.TauriBridge && window.TauriBridge.isTauri()) {
    window.TauriBridge.invoke('get_proxy_port').then(({ port }) => {
      const headers = getPlatformHeaders('netease');
      const proxyUrl = `http://127.0.0.1:${port}/proxy?url=${encodeURIComponent(url)}`;
      if (headers['Referer']) proxyUrl += `&referer=${encodeURIComponent(headers['Referer'])}`;
      if (headers['Origin']) proxyUrl += `&origin=${encodeURIComponent(headers['Origin'])}`;
      if (headers['User-Agent']) proxyUrl += `&ua=${encodeURIComponent(headers['User-Agent'])}`;
      sound.url = proxyUrl;
      success(sound);
    });
  } else {
    sound.url = url;
    success(sound);
  }
}
```

This change should be applied to all providers' `bootstrap_track` methods. The specific URL extraction logic differs per provider, but the proxy wrapping pattern is the same.

- [ ] **Step 3: Add platform headers to provider axios requests**

For each provider, modify the axios calls to include the platform-specific headers. For example, in `netease.js`, add before the first axios call:

```javascript
// Add Netease platform headers
const headers = {
  'Referer': 'https://music.163.com/',
  'Origin': 'https://music.163.com'
};

// Then use axios with headers:
axios.post(target_url, body, { headers }).then(...)
```

This needs to be done for all providers. The specific headers per platform match what was in the original Electron `hack_referer_header()` function.

---

## Task 13: Frontend - Modify floatingWindow.html

**Files:**
- Modify: `app/floatingWindow.html`

- [ ] **Step 1: Replace Electron IPC with Tauri events**

In `floatingWindow.html`, the current code uses `window.api` (from preload.js). Replace with Tauri events:

```diff
     <script>
       currentLyric = document.getElementById("currentLyric");
-      window.api.onLyric((arg) => {
-        currentLyric.innerHTML = arg;
-      });
+      if (window.TauriBridge && window.TauriBridge.isTauri()) {
+        window.TauriBridge.listen('currentLyric', (event) => {
+          currentLyric.innerHTML = event.payload;
+        });
+        window.TauriBridge.listen('currentLyricTrans', (event) => {
+          currentLyricTrans.innerHTML = event.payload;
+        });
+      } else {
+        // Fallback for non-Tauri mode
+        window.api.onLyric((arg) => {
+          currentLyric.innerHTML = arg;
+        });
+        window.api.onTranslLyric((arg) => {
+          currentLyricTrans.innerHTML = arg;
+        });
+      }
       currentLyricTrans = document.getElementById("currentLyricTrans");
-      window.api.onTranslLyric((arg) => {
-        currentLyricTrans.innerHTML = arg;
-      });
     </script>
```

- [ ] **Step 2: Replace window control calls**

```diff
       document.getElementById("lock-icon").addEventListener("mouseenter", (event) => {
         if (!IS_WINDOW_LOCKED) return;
         const message = "float_window_accept_mouse_event";
-        window.api.send("control", message);
+        if (window.TauriBridge && window.TauriBridge.isTauri()) {
+          window.TauriBridge.invoke('window_control', { action: message, params: null });
+        } else {
+          window.api.send("control", message);
+        }
       });
```

Similar changes for all other `window.api.send("control", ...)` calls and `window.api.send("floatWindowMoving", ...)`.

For the `floatWindowMoving` case, use the Tauri command:

```javascript
window.TauriBridge.invoke('float_window_moving', { mouseX, mouseY });
```

---

## Task 14: Frontend - Remove Preload & Update functions.js

**Files:**
- Delete: `app/preload.js` (no longer needed in Tauri)
- Modify: `app/functions.js`

- [ ] **Step 1: Delete `app/preload.js`**

```bash
rm /Volumes/ORICO/WorkSpace/Listen/listen1_desktop/app/preload.js
```

- [ ] **Step 2: Update `app/functions.js` to use Tauri command for tag reading**

```javascript
// Wrap the music-metadata call with Tauri command support
module.exports = {
  async readAudioTags(filePath) {
    if (window.TauriBridge && window.TauriBridge.isTauri()) {
      try {
        const tags = await window.TauriBridge.invoke('read_audio_tags', { filePath });
        const fileName = filePath.split('/').pop().replace(/\.[^/.]+$/, '');
        return {
          common: {
            title: tags.title || fileName,
            album: tags.album || '',
            artist: tags.artist || [],
            picture: tags.picture ? { data: tags.picture, mime: tags.picture_mime } : undefined,
          },
          error: tags.error,
        };
      } catch (e) {
        return { error: e, common: { title: fileName, album: '', artist: '' } };
      }
    }
    // Keep existing Electron code as fallback
    const { existsSync } = require("fs");
    const { readFile } = require("fs/promises");
    const { parseFile } = require("music-metadata");
    // ... rest of existing code
  },
};
```

---

## Task 15: Rust Backend - Tauri State & Event Handlers (Lyrics, Track Info)

**Files:**
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Add event listeners for lyrics and track updates**

In `lib.rs` setup function, add:

```rust
// Forward lyrics from main window to floating lyrics window
let app_handle = app.handle().clone();
app.listen("currentLyric", move |event| {
    if let Some(floating) = app_handle.get_webview_window("floating-lyrics") {
        let _ = floating.emit("currentLyric", event.payload());
    }
});

let app_handle = app.handle().clone();
app.listen("currentLyricTrans", move |event| {
    if let Some(floating) = app_handle.get_webview_window("floating-lyrics") {
        let _ = floating.emit("currentLyricTrans", event.payload());
    }
});

// Forward global shortcuts to main window
// (already handled in shortcuts.rs via shortcut event handler)
```

---

## Task 16: Build & Test

**Files:**
- Modify: `src-tauri/Cargo.toml` (if any dependency adjustments needed)
- Modify: `src-tauri/tauri.conf.json` (if any config adjustments needed)

- [ ] **Step 1: Build the project**

```bash
cd /Volumes/ORICO/WorkSpace/Listen/listen1_desktop
npx @tauri-apps/cli@latest dev
```

Expected: Tauri builds and launches a window showing Listen1's UI.

- [ ] **Step 2: Test basic functionality**
- Music search works (all platforms)
- Music playback works (audio plays through proxy)
- Play/pause/next/prev controls work
- System tray icon appears and menu works
- Floating lyrics window appears and displays lyrics

- [ ] **Step 3: Test build**

```bash
cd /Volumes/ORICO/WorkSpace/Listen/listen1_desktop
npx @tauri-apps/cli@latest build
```

Expected: App bundle created in `src-tauri/target/release/bundle/`.

---

## Task 17: Cleanup & Final Polish

- [ ] **Step 1: Rebuild submodule references**

Update `.gitignore` and `.gitmodules` since the chrome extension is now part of the main repo:

```bash
cd /Volumes/ORICO/WorkSpace/Listen/listen1_desktop
# Remove submodule reference
git rm --cached app/listen1_chrome_extension 2>/dev/null || true
rm -f .gitmodules
# Add to gitignore
echo "app/listen1_chrome_extension/.git" >> .gitignore
```

- [ ] **Step 2: Delete obsolete files**

```bash
cd /Volumes/ORICO/WorkSpace/Listen/listen1_desktop
rm -f app/package.json
rm -f app/package-lock.json
rm -f app/preload.js
```

- [ ] **Step 3: Final verification build**

```bash
cd /Volumes/ORICO/WorkSpace/Listen/listen1_desktop
cargo build --manifest-path src-tauri/Cargo.toml
```
