//! Quitting from the Dock, or as the user logs out, asks as `⌘Q` does
//! (F43-7). macOS asks the application's delegate whether to terminate;
//! Tauri's delegate does not answer, so Quas quit at once, without asking
//! and without telling quasd. The answer here is to cancel and ask, unless
//! quitting was confirmed already.

use std::sync::OnceLock;

use tauri::AppHandle;

static APP: OnceLock<AppHandle> = OnceLock::new();

/// Answers `applicationShouldTerminate:` for the application's delegate.
/// Runs on the main thread, once the delegate is set.
#[cfg(target_os = "macos")]
pub fn install(app: &AppHandle) {
    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
    use objc2::{msg_send, sel};

    if APP.set(app.clone()).is_err() {
        return;
    }
    // SAFETY: on the main thread, the shared application and its delegate
    // exist; the method replaced takes (self, _cmd, sender) and returns an
    // NSApplicationTerminateReply, as `should_terminate` does.
    unsafe {
        let Some(application) = AnyClass::get(c"NSApplication") else { return };
        let shared: *mut AnyObject = msg_send![application, sharedApplication];
        let delegate: *mut AnyObject = msg_send![shared, delegate];
        if delegate.is_null() {
            return;
        }
        let class = objc2::ffi::object_getClass(delegate) as *mut AnyClass;
        let answer: unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize = should_terminate;
        let imp: Imp = std::mem::transmute(answer);
        objc2::ffi::class_replaceMethod(class, sel!(applicationShouldTerminate:), imp, c"Q@:@".as_ptr());
    }
}

#[cfg(not(target_os = "macos"))]
pub fn install(_app: &AppHandle) {}

#[cfg(target_os = "macos")]
unsafe extern "C-unwind" fn should_terminate(
    _this: *mut objc2::runtime::AnyObject,
    _cmd: objc2::runtime::Sel,
    _sender: *mut objc2::runtime::AnyObject,
) -> usize {
    const TERMINATE_CANCEL: usize = 0;
    const TERMINATE_NOW: usize = 1;
    let Some(app) = APP.get() else { return TERMINATE_NOW };
    if crate::quit_confirmed(app) {
        return TERMINATE_NOW;
    }
    crate::request_quit(app);
    TERMINATE_CANCEL
}
