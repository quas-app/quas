//! Lets the webview draw at the display's full refresh rate (F27-5).
//!
//! WebKit draws pages at about 60 frames a second by default, even on 120 Hz
//! displays, through its "Prefer Page Rendering Updates near 60fps" feature.
//! Terminals then follow a dragged edge at half the rate of other apps. The
//! feature is turned off through WebKit's private feature API; when that API
//! is missing, nothing changes.

/// Turns off the 60 fps preference of `window`'s webview.
#[cfg(target_os = "macos")]
pub fn allow_full_rate(window: &tauri::WebviewWindow) {
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use objc2::sel;
    use objc2_foundation::NSString;

    const FEATURE: &str = "PreferPageRenderingUpdatesNear60FPSEnabled";
    let _ = window.with_webview(|webview| {
        // SAFETY: every message is checked with respondsToSelector: first,
        // and is sent to the WKWebView, its preferences or WebKit's feature
        // objects, on the main thread with_webview runs on.
        unsafe {
            let Some(class) = AnyClass::get(c"WKPreferences") else { return };
            let features_known: Bool = msg_send![class, respondsToSelector: sel!(_features)];
            let view: *mut AnyObject = webview.inner().cast();
            let configuration: *mut AnyObject = msg_send![view, configuration];
            let preferences: *mut AnyObject = msg_send![configuration, preferences];
            let settable: Bool = msg_send![preferences, respondsToSelector: sel!(_setEnabled:forFeature:)];
            if !features_known.as_bool() || !settable.as_bool() {
                return;
            }
            let features: *mut AnyObject = msg_send![class, _features];
            let count: usize = msg_send![features, count];
            for index in 0..count {
                let feature: *mut AnyObject = msg_send![features, objectAtIndex: index];
                let key: *mut NSString = msg_send![feature, key];
                if !key.is_null() && (*key).to_string() == FEATURE {
                    let _: () = msg_send![preferences, _setEnabled: Bool::NO, forFeature: feature];
                }
            }
        }
    });
}

#[cfg(not(target_os = "macos"))]
pub fn allow_full_rate(_window: &tauri::WebviewWindow) {}
