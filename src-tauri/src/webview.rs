use tauri::{plugin, webview::PlatformWebview, Wry};
use url::Url;

// Articles, images and audio are fetched separately. Only the app shell should
// ever be a top-level page, including after restoring the window from the tray.
fn app_page(url: &Url, dev: bool) -> bool {
    matches!(url.path(), "/" | "/index.html")
        && match (url.scheme(), url.host_str(), url.port()) {
            ("tauri", Some("localhost"), None)
            | ("http" | "https", Some("tauri.localhost"), None) => true,
            ("http", Some("127.0.0.1"), Some(1420)) => dev,
            _ => false,
        }
}

pub fn desktop() -> plugin::TauriPlugin<Wry> {
    plugin::Builder::new("desktop-controls")
        .on_navigation(|_, url| app_page(url, tauri::is_dev()))
        .on_webview_ready(|view| {
            if let Err(error) = view.with_webview(configure) {
                eprintln!("Could not configure desktop controls: {error}");
            }
        })
        .build()
}

#[cfg(windows)]
fn configure(view: PlatformWebview) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Settings3, ICoreWebView2Settings5, ICoreWebView2Settings6,
    };
    use windows_core::Interface;
    // SAFETY: with_webview runs on the UI thread that owns this WebView2
    // controller. The COM settings never leave this callback.
    unsafe {
        let Ok(settings) = view.controller().CoreWebView2().and_then(|v| v.Settings()) else {
            return;
        };
        let _ = settings.SetAreDefaultContextMenusEnabled(false);
        let _ = settings.SetAreDevToolsEnabled(false);
        let _ = settings.SetIsStatusBarEnabled(false);
        let _ = settings.SetIsZoomControlEnabled(false);
        if let Ok(keys) = settings.cast::<ICoreWebView2Settings3>() {
            let _ = keys.SetAreBrowserAcceleratorKeysEnabled(false);
        }
        if let Ok(zoom) = settings.cast::<ICoreWebView2Settings5>() {
            let _ = zoom.SetIsPinchZoomEnabled(false);
        }
        if let Ok(gestures) = settings.cast::<ICoreWebView2Settings6>() {
            let _ = gestures.SetIsSwipeNavigationEnabled(false);
        }
    }
}

#[cfg(target_os = "linux")]
fn configure(view: PlatformWebview) {
    use webkit2gtk::{SettingsExt, WebViewExt};
    let browser = view.inner();
    browser.connect_context_menu(|_, _, _, _| true);
    if let Some(settings) = browser.settings() {
        settings.set_enable_developer_extras(false);
        settings.set_enable_back_forward_navigation_gestures(false);
    }
}

#[test]
fn navigation_stays_in_the_app() {
    for page in ["tauri://localhost/", "http://tauri.localhost/index.html"] {
        assert!(app_page(&Url::parse(page).unwrap(), false));
    }
    let dev = Url::parse("http://127.0.0.1:1420/").unwrap();
    assert!(app_page(&dev, true));
    assert!(!app_page(&dev, false));
    for page in [
        "https://example.org/",
        "http://tauri.localhost.evil.org/",
        "file:///index.html",
        "http://tauri.localhost/other",
    ] {
        assert!(!app_page(&Url::parse(page).unwrap(), true));
    }
}
