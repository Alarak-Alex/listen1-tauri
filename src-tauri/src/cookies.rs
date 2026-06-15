use std::sync::mpsc;
use tauri::Manager;

#[cfg(target_os = "macos")]
pub fn sync_webview_cookies_to_jar(
    app: &tauri::AppHandle,
    domain_hint: &str,
    jar: &std::sync::Arc<reqwest::cookie::Jar>,
) -> Result<(), String> {
    use std::ffi::CStr;

    let (tx, rx) = mpsc::channel();
    let jar = std::sync::Arc::clone(jar);
    let hint = domain_hint.to_string();
    let app_clone = app.clone();

    // Must run WKWebView operations on the main thread
    let result = app.run_on_main_thread(move || {
        if let Some(window) = app_clone.get_webview_window("main") {
            let tx2 = tx.clone();
            if let Err(e) = window.with_webview(move |platform_webview| {
                unsafe {
                    use block2::ConcreteBlock;
                    use objc2::msg_send;
                    use objc2::runtime::Object;
                    use std::ffi::CStr;

                    let wk_ptr: *mut std::ffi::c_void = platform_webview.inner();
                    let wk: *mut Object = wk_ptr as *mut Object;
                    if wk.is_null() {
                        log::error!("WKWebView pointer is null!");
                        let _ = tx2.send(());
                        return;
                    }

                    let config: *mut Object = msg_send![wk, configuration];
                    let store: *mut Object = msg_send![config, websiteDataStore];
                    let cookie_store: *mut Object = msg_send![store, httpCookieStore];

                    let jar_clone = std::sync::Arc::clone(&jar);
                    let jar_clone2 = std::sync::Arc::clone(&jar_clone);
                    let handler = ConcreteBlock::new(move |cookies: *mut Object| {
                        let count: usize = msg_send![cookies, count];
                        log::info!("Got {} cookies from WKHTTPCookieStore", count);
                        for i in 0..count {
                            let cookie: *mut Object = msg_send![cookies, objectAtIndex: i as usize];
                            if cookie.is_null() { continue; }

                            let name_ptr: *mut Object = msg_send![cookie, name];
                            let value_ptr: *mut Object = msg_send![cookie, value];
                            let domain_ptr: *mut Object = msg_send![cookie, domain];

                            if name_ptr.is_null() || value_ptr.is_null() || domain_ptr.is_null() {
                                continue;
                            }

                            let name = CStr::from_ptr(msg_send![name_ptr, UTF8String])
                                .to_str().unwrap_or("");
                            let value = CStr::from_ptr(msg_send![value_ptr, UTF8String])
                                .to_str().unwrap_or("");
                            let domain = CStr::from_ptr(msg_send![domain_ptr, UTF8String])
                                .to_str().unwrap_or("");

                            if name.is_empty() { continue; }

                            let cookie_str = format!("{}={}; Domain={}; Path=/", name, value, domain);
                            if let Ok(url) = url::Url::parse(&format!("https://{}", domain)) {
                                jar_clone2.add_cookie_str(&cookie_str, &url);
                            }
                        }
                        let _ = tx2.send(());
                    });
                    let block = handler.copy();
                    let _: () = msg_send![cookie_store, getAllCookies: &*block];
                    std::mem::forget(handler);
                }
            }) {
                log::error!("with_webview error: {}", e);
            }
        } else {
            log::error!("Main window not found!");
        }
    });

    match result {
        Err(e) => {
            log::warn!("Failed to dispatch to main thread: {}", e);
            Err(format!("Failed to dispatch to main thread: {}", e))
        }
        Ok(()) => match rx.recv_timeout(std::time::Duration::from_secs(3)) {
            Ok(_) => {
                log::info!("Cookies synced for domain: {}", hint);
                Ok(())
            }
            Err(e) => {
                log::warn!("Cookie sync timeout for {}: {}", hint, e);
                Err(format!("Cookie sync failed: {}", e))
            }
        },
    }
}

#[cfg(not(target_os = "macos"))]
pub fn sync_webview_cookies_to_jar(
    _app: &tauri::AppHandle,
    _domain_hint: &str,
    _jar: &std::sync::Arc<reqwest::cookie::Jar>,
) -> Result<(), String> {
    log::warn!("Cookie sync not supported on this platform");
    Err("Cookie sync is only supported on macOS".to_string())
}
