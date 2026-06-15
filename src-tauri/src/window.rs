use tauri::{AppHandle, Manager, Runtime, WebviewUrl, WebviewWindowBuilder};

pub fn setup_windows<R: Runtime>(app: &AppHandle<R>) -> Result<(), Box<dyn std::error::Error>> {
    let _main_window = WebviewWindowBuilder::new(
        app,
        "main",
        WebviewUrl::App("listen1.html".into()),
    )
    .title("Listen1")
    .inner_size(1000.0, 670.0)
    .min_inner_size(600.0, 300.0)
    .decorations(false)
    .resizable(true)
    .build()?;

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
    .resizable(true)
    .build()?;

    // After building, set additional window properties via Tauri's window API
    if let Some(window) = app.get_webview_window("floating-lyrics") {
        let _ = window.set_skip_taskbar(true);
        let _ = window.set_always_on_top(true);
    }

    Ok(())
}
