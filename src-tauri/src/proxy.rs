use axum::{
    extract::{Query, State as AxumState},
    http::{HeaderMap, HeaderValue, Method, StatusCode},
    response::IntoResponse,
    routing::get,
    Router,
};
use log::{info, warn};
use rand::Rng;
use serde::Deserialize;
use std::sync::Arc;
use reqwest::cookie::Jar;
use reqwest::cookie::CookieStore;
use std::net::SocketAddr;
use tauri::AppHandle;

#[derive(Clone)]
struct ProxyAppState {
    client: reqwest::Client,
    cookie_jar: Arc<Jar>,
}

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

const MOBILE_UA: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 14_3 like Mac OS X) AppleWebKit/534.30 (KHTML, like Gecko) Version/4.0 Mobile Safari/534.30";
const DESKTOP_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";

fn auto_platform_headers(url: &str) -> (Option<&str>, Option<&str>, Option<&str>) {
    let mut referer: Option<&str> = None;
    let mut origin: Option<&str> = None;
    let mut ua: Option<&str> = None;

    if url.contains("music.163.com") || url.contains("interface3.music.163.com") {
        referer = Some("https://music.163.com/");
    } else if url.contains("c.y.qq.com") {
        referer = Some("https://y.qq.com/");
        origin = Some("https://y.qq.com");
    } else if url.contains("y.qq.com") || url.contains("qqmusic.qq.com") || url.contains("music.qq.com") || url.contains("imgcache.qq.com") {
        referer = Some("https://y.qq.com/");
    } else if url.contains("kugou.com") {
        referer = Some("https://www.kugou.com/");
        ua = Some(MOBILE_UA);
    } else if url.contains("m.kugou.com") {
        ua = Some(MOBILE_UA);
    } else if url.contains("kuwo.cn") {
        referer = Some("http://www.kuwo.cn/");
    } else if url.contains("bilibili.com") || url.contains("bilivideo.com") {
        referer = Some("https://www.bilibili.com/");
    } else if url.contains(".bilivideo.cn") {
        referer = Some("https://www.bilibili.com/");
        origin = Some("https://www.bilibili.com/");
    } else if url.contains("migu.cn") {
        referer = Some("https://music.migu.cn/v3/music/player/audio?from=migu");
    } else if url.contains("m.music.migu.cn") {
        referer = Some("https://m.music.migu.cn/");
    }

    (referer, origin, ua)
}

async fn proxy_handler(
    AxumState(state): AxumState<ProxyAppState>,
    method: Method,
    Query(params): Query<ProxyParams>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let _parsed = url::Url::parse(&params.url)
        .map_err(|e| (StatusCode::BAD_REQUEST, format!("Invalid URL: {}", e)))?;

    let client = state.client.clone();

    // Auto-detect platform headers from URL, then override with explicit params
    let (auto_ref, auto_origin, auto_ua) = auto_platform_headers(&params.url);

    // Log cookies and headers for debugging
    let has_cookie = headers.get("cookie").is_some();
    let has_authorization = headers.get("authorization").is_some();
    if has_cookie || params.url.contains("login") || params.url.contains("account/get") {
        log::info!("Proxy request: {} (cookies: {}, auth: {})", params.url, has_cookie, has_authorization);
    }

    // Forward relevant request headers (body, range, content-type), NOT platform-specific headers
    let payload_headers = [
        "range", "if-range", "if-modified-since", "if-none-match",
        "content-type", "accept",
    ];

    let mut req_builder = client.request(method.clone(), &params.url);
    for (name, value) in headers.iter() {
        let name_str = name.as_str().to_lowercase();
        if payload_headers.contains(&name_str.as_str()) {
            req_builder = req_builder.header(name.clone(), value.clone());
        }
    }

    // Set User-Agent: explicit param > auto-detect > browser's original UA > DESKTOP_UA
    let browser_ua = headers.get("user-agent").and_then(|v| v.to_str().ok());
    let ua = params.ua.as_deref()
        .or(auto_ua)
        .or(browser_ua)
        .unwrap_or(DESKTOP_UA);
    req_builder = req_builder.header("User-Agent", ua);

    // Set Referer: explicit param > auto-detect
    let referer = params.referer.as_deref().or(auto_ref);
    if let Some(r) = referer {
        if !r.is_empty() {
            req_builder = req_builder.header("Referer", r);
        }
    }

    // Set Origin: explicit param > auto-detect
    let origin = params.origin.as_deref().or(auto_origin);
    if let Some(o) = origin {
        if !o.is_empty() {
            req_builder = req_builder.header("Origin", o);
        }
    }

    // Add cookies from the shared jar
    let target_url = url::Url::parse(&params.url).ok();
    if let Some(ref t_url) = target_url {
        if let Some(cookie_val) = state.cookie_jar.cookies(t_url) {
            req_builder = req_builder.header("Cookie", cookie_val);
        }
    }

    // Forward body for POST/PUT requests
    if method == Method::POST || method == Method::PUT || method == Method::PATCH {
        if !body.is_empty() {
            req_builder = req_builder.body(body.to_vec());
        }
    }

    let response = req_builder.send().await
        .map_err(|e| {
            warn!("Proxy request failed for {}: {}", params.url, e);
            (StatusCode::BAD_GATEWAY, format!("Upstream error: {}", e))
        })?;

    let status = response.status();
    let resp_headers = response.headers().clone();
    let resp_body = response.bytes().await
        .map_err(|_| (StatusCode::BAD_GATEWAY, "Failed to read response body".into()))?;

    // Store Set-Cookie headers from response in shared cookie jar
    if let Some(ref t_url) = target_url {
        for (name, value) in &resp_headers {
            if name.as_str().eq_ignore_ascii_case("set-cookie") {
                if let Ok(cs) = value.to_str() {
                    state.cookie_jar.add_cookie_str(cs, t_url);
                }
            }
        }
    }

    // Build response with CORS headers
    let mut res_builder = axum::response::Response::builder()
        .status(status);

    // Use the request's Origin header for CORS (enables credentials support)
    let cors_origin = headers
        .get("origin")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("*");
    res_builder = res_builder
        .header("Access-Control-Allow-Origin", cors_origin)
        .header("Access-Control-Allow-Credentials", "true")
        .header("Access-Control-Allow-Methods", "GET, POST, PUT, DELETE, OPTIONS, HEAD")
        .header("Access-Control-Allow-Headers", "*");

    // Forward essential response headers
    let forward_response_headers = [
        "content-type", "content-length", "accept-ranges", "content-range",
        "content-disposition", "cache-control", "expires", "etag", "last-modified",
        "set-cookie",
    ];

    for header_name in &forward_response_headers {
        if let Some(value) = resp_headers.get(*header_name) {
            res_builder = res_builder.header(*header_name, value.clone());
        }
    }

    res_builder
        .body(axum::body::Body::from(resp_body))
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, format!("Response error: {}", e)))
}

async fn proxy_options_handler(AxumState(_): AxumState<ProxyAppState>) -> impl IntoResponse {
    let mut headers = HeaderMap::new();
    headers.insert("Access-Control-Allow-Origin", HeaderValue::from_static("*"));
    headers.insert("Access-Control-Allow-Methods", HeaderValue::from_static("GET, POST, PUT, DELETE, OPTIONS, HEAD"));
    headers.insert("Access-Control-Allow-Headers", HeaderValue::from_static("*"));
    (StatusCode::OK, headers)
}

#[derive(Deserialize)]
struct CookieCaptureParams {
    cookies: String,
    domain: String,
}

async fn cookie_capture_handler(
    AxumState(state): AxumState<ProxyAppState>,
    Query(params): Query<CookieCaptureParams>,
) -> impl IntoResponse {
    // Parse and store cookies from document.cookie format
    for cookie_pair in params.cookies.split("; ") {
        let cookie_str = format!("{}; Domain={}; Path=/", cookie_pair, params.domain);
        if let Ok(url) = url::Url::parse(&format!("https://{}", params.domain)) {
            state.cookie_jar.add_cookie_str(&cookie_str, &url);
        }
    }
    // Return 1x1 transparent GIF for image-based requests
    let gif = &[71, 73, 70, 56, 57, 97, 1, 0, 1, 0, 128, 0, 0, 0, 0, 0, 255, 255, 255, 33, 249, 4, 1, 0, 0, 0, 0, 44, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 68, 1, 0, 59];
    (StatusCode::OK, [("Content-Type", "image/gif")], gif.as_slice())
}

pub fn start_proxy(app_handle: &AppHandle, cookie_jar: Arc<Jar>) -> Result<u16, Box<dyn std::error::Error>> {
    let port: u16 = rand::thread_rng().gen_range(49152..65535);

    let client = reqwest::Client::builder()
        .cookie_store(true)
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()?;

    let state = ProxyAppState { client, cookie_jar };

    let app = Router::new()
        .route("/proxy", get(proxy_handler).post(proxy_handler).options(proxy_options_handler))
        .route("/proxy/{*path}", get(proxy_handler).post(proxy_handler).options(proxy_options_handler))
        .route("/cookie-capture", get(cookie_capture_handler))
        .with_state(state);

    let addr = SocketAddr::from(([127, 0, 0, 1], port));

    let _clone = app_handle.clone();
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
