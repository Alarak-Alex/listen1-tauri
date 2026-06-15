use crate::AppState;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

#[derive(Serialize)]
pub struct ProxyPortResponse {
    pub port: u16,
}

#[tauri::command]
pub fn get_proxy_port(state: State<AppState>) -> ProxyPortResponse {
    let port = *state.proxy_port.lock().unwrap();
    ProxyPortResponse { port }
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
            // Tauri windows accept mouse events by default
        }
        "float_window_ignore_mouse_event" => {
            // Tauri windows accept mouse events by default
        }
        "float_window_close"
        | "float_window_font_small"
        | "float_window_font_large"
        | "float_window_background_light"
        | "float_window_background_dark"
        | "float_window_font_change_color" => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.emit("lyricWindow", &action);
            }
        }
        "update_lyric_floating_window_css" => {
            // CSS updates handled from frontend directly
        }
        "get_proxy_config" => {
            if let Some(window) = app.get_webview_window("main") {
                let config = get_proxy_config_inner();
                let _ = window.emit("proxyConfig", serde_json::to_string(&config).unwrap_or_default());
            }
        }
        "update_proxy_config" => {
            if let Some(json) = params {
                let _ = serde_json::from_str::<ProxyConfig>(&json);
                // Store proxy config via Tauri store plugin
            }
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
pub fn get_cookie(_url: String, _name: String) -> Result<Option<CookieData>, String> {
    // In Tauri v2 webview, cookies are managed by the webview natively.
    // For the music provider use case, HTTP requests through reqwest
    // maintain their own cookie jar, and the audio proxy doesn't need cookies.
    // The provider JS code is expected to handle cookies via the Tauri HTTP plugin
    // or through the webview's native cookie store.
    Ok(None)
}

#[tauri::command]
pub fn set_cookie(_cookie: HashMap<String, String>) -> Result<(), String> {
    Ok(())
}

#[tauri::command]
pub fn remove_cookie(_url: String, _name: String) -> Result<(), String> {
    Ok(())
}

#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    log::info!("open_url called with: {}", url);
    let parsed = url::Url::parse(&url).map_err(|e| format!("Invalid URL: {}", e))?;
    let _window = WebviewWindowBuilder::new(
        &app,
        "login-popup",
        WebviewUrl::External(parsed),
    )
    .title("Login")
    .inner_size(985.0, 700.0)
    .resizable(true)
    .build()
    .map_err(|e| e.to_string())?;
    Ok(())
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

#[derive(Debug, Serialize, Deserialize)]
pub struct ProxyConfig {
    pub mode: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy_rules: Option<String>,
}

fn get_proxy_config_inner() -> ProxyConfig {
    ProxyConfig {
        mode: "system".to_string(),
        proxy_rules: None,
    }
}

#[tauri::command]
pub fn get_proxy_config() -> ProxyConfig {
    get_proxy_config_inner()
}

#[tauri::command]
pub fn set_proxy_config(_config: ProxyConfig) {
    // Save to Tauri store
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
    let method = reqwest::Method::from_bytes(args.method.as_bytes())
        .map_err(|e| format!("Invalid HTTP method: {}", e))?;

    let mut req_builder = client.request(method, &args.url);

    for (key, value) in &args.headers {
        req_builder = req_builder.header(key.as_str(), value.as_str());
    }

    if let Some(body) = &args.body {
        if !body.is_empty() {
            req_builder = req_builder.body(body.clone());
        }
    }

    let response = req_builder.send().await.map_err(|e| format!("HTTP request failed: {}", e))?;
    let status = response.status().as_u16();
    let response_headers: HashMap<String, String> = response
        .headers()
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
        .collect();
    let body = response.text().await.map_err(|e| format!("Failed to read response: {}", e))?;

    Ok(HttpResponse {
        status,
        body,
        headers: response_headers,
    })
}

#[tauri::command]
pub fn forward_event(app: AppHandle, name: String, payload: String) -> Result<(), String> {
    match name.as_str() {
        "currentLyric" | "currentLyricTrans" => {
            if let Some(floating) = app.get_webview_window("floating-lyrics") {
                // Parse the JSON payload
                if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&payload) {
                    let lyric = parsed.get("lyric").and_then(|v| v.as_str()).unwrap_or("");
                    let tlyric = parsed.get("tlyric").and_then(|v| v.as_str()).unwrap_or("");
                    let escaped = lyric.replace('\'', "\\'");
                    let escaped_t = tlyric.replace('\'', "\\'");
                    let js = format!(
                        "document.getElementById('currentLyric').innerHTML = '{}'; document.getElementById('currentLyricTrans').innerHTML = '{}';",
                        escaped, escaped_t
                    );
                    let _ = floating.eval(&js);
                } else {
                    // Plain string fallback
                    let escaped = payload.replace('\'', "\\'");
                    let js = format!(
                        "document.getElementById('currentLyric').innerHTML = '{}';",
                        escaped
                    );
                    let _ = floating.eval(&js);
                }
            }
        }
        _ => {}
    }
    Ok(())
}

#[tauri::command]
pub fn store_cookies(
    state: tauri::State<crate::AppState>,
    cookies: String,
    domain: String,
) -> Result<(), String> {
    let jar = &state.cookie_jar;
    for cookie_pair in cookies.split("; ") {
        let cookie_str = format!("{}; Domain={}; Path=/", cookie_pair, domain);
        if let Ok(url) = url::Url::parse(&format!("https://{}", domain)) {
            jar.add_cookie_str(&cookie_str, &url);
            log::info!("Stored cookie: {}", cookie_pair);
        }
    }
    Ok(())
}


#[tauri::command]
pub fn capture_login_cookies(app: AppHandle, domain: String) -> Result<(), String> {
    log::info!("capture_login_cookies for domain: {}", domain);
    let state = app.state::<AppState>();
    let jar = state.cookie_jar.clone();
    crate::cookies::sync_webview_cookies_to_jar(&app, &domain, &jar)
}