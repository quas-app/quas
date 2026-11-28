//! Agent notifications in macOS's Notification Center (F47-8), shown while
//! Quas is in the back. Clicking one brings Quas to the front and tells the
//! page which tab it was for.

use tauri::{AppHandle, Emitter, Manager};

/// Event the page listens to, with the tab's own id (F20-9).
pub const CLICKED_EVENT: &str = "notice-clicked";

/// Shows a notification titled `title`, with `subtitle` above `message`, for tab `terminal`.
#[tauri::command]
pub fn notice_show(app: AppHandle, title: String, subtitle: String, message: String, terminal: String) {
    #[cfg(target_os = "macos")]
    std::thread::spawn(move || {
        use mac_notification_sys::{Notification, NotificationResponse};
        // Delivered as Quas; a build macOS does not know yet, as under
        // `tauri dev`, delivers as the default app instead. Set only once.
        let _ = mac_notification_sys::set_application(&app.config().identifier);
        // Waits on this thread until the notification is clicked or dismissed.
        let response = Notification::new().title(&title).subtitle(&subtitle).message(&message).wait_for_click(true).send();
        if matches!(response, Ok(NotificationResponse::Click)) {
            bring_to_front(&app);
            let _ = app.emit(CLICKED_EVENT, terminal);
        }
    });
    #[cfg(not(target_os = "macos"))]
    let _ = (app, title, subtitle, message, terminal);
}

fn bring_to_front(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}
