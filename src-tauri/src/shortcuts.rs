use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub fn setup_shortcuts<R: Runtime>(app: &AppHandle<R>) -> Result<(), Box<dyn std::error::Error>> {
    // Platform-specific modifier: Meta (⌘ on macOS), Ctrl on other platforms
    let modifiers = if cfg!(target_os = "macos") {
        "Alt+Meta"
    } else {
        "Alt+Ctrl"
    };

    let shortcut_defs = [
        (format!("{}+ArrowLeft", modifiers), "left"),
        (format!("{}+ArrowRight", modifiers), "right"),
        (format!("{}+Space", modifiers), "space"),
        ("MediaTrackPrevious".to_string(), "left"),
        ("MediaTrackNext".to_string(), "right"),
        ("MediaPlayPause".to_string(), "space"),
    ];

    for (key_combo, msg) in &shortcut_defs {
        let msg = msg.to_string();
        let js = format!(
            "window.dispatchEvent(new CustomEvent('globalShortcut', {{detail: '{}'}}))",
            msg
        );
        match app.global_shortcut().on_shortcut(key_combo.as_str(), move |app_handle, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                if let Some(window) = app_handle.get_webview_window("main") {
                    let _ = window.eval(&js);
                }
            }
        }) {
            Ok(_) => {}
            Err(_) => {
                // Media key shortcuts may not be available on all platforms
            }
        }
    }

    Ok(())
}
