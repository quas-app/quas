//! Reads and selects the keyboard input source, so each tab can keep its own
//! (F9). macOS shares one input source across apps, and the whole app is one
//! window, so the app switches it itself when the active tab changes.
//!
//! The Text Input Sources functions belong to the main thread, which is where
//! Tauri runs commands that are not `async`.

#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::c_void;

    use core_foundation::array::{CFArray, CFArrayRef};
    use core_foundation::base::{CFType, TCFType};
    use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
    use core_foundation::string::{CFString, CFStringRef};

    type TISInputSourceRef = *const c_void;

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        static kTISPropertyInputSourceID: CFStringRef;
        fn TISCopyCurrentKeyboardInputSource() -> TISInputSourceRef;
        fn TISCopyCurrentASCIICapableKeyboardInputSource() -> TISInputSourceRef;
        fn TISGetInputSourceProperty(source: TISInputSourceRef, key: CFStringRef) -> *const c_void;
        fn TISCreateInputSourceList(properties: CFDictionaryRef, include_all_installed: bool) -> CFArrayRef;
        fn TISSelectInputSource(source: TISInputSourceRef) -> i32;
    }

    unsafe extern "C" {
        fn CFRelease(object: *const c_void);
    }

    /// Id of the current keyboard input source, such as
    /// `com.apple.inputmethod.Korean.2SetKorean`.
    pub fn current() -> Option<String> {
        unsafe { id_of_owned(TISCopyCurrentKeyboardInputSource()) }
    }

    /// Id of the English, or ASCII-capable, input source the user would get
    /// by switching away from a language like Korean, such as
    /// `com.apple.keylayout.ABC` or `com.apple.keylayout.US`.
    pub fn english() -> Option<String> {
        unsafe { id_of_owned(TISCopyCurrentASCIICapableKeyboardInputSource()) }
    }

    /// The id of a source this function takes ownership of and releases.
    unsafe fn id_of_owned(source: TISInputSourceRef) -> Option<String> {
        if source.is_null() {
            return None;
        }
        unsafe {
            let id = TISGetInputSourceProperty(source, kTISPropertyInputSourceID);
            // The property is owned by the source, so it is read before release.
            let result = (!id.is_null()).then(|| CFString::wrap_under_get_rule(id as CFStringRef).to_string());
            CFRelease(source);
            result
        }
    }

    /// Selects the enabled input source with the given id.
    pub fn select(id: &str) -> Result<(), String> {
        unsafe {
            let key = CFString::wrap_under_get_rule(kTISPropertyInputSourceID);
            let filter = CFDictionary::from_CFType_pairs(&[(key.as_CFType(), CFString::new(id).as_CFType())]);
            let list = TISCreateInputSourceList(filter.as_concrete_TypeRef(), false);
            if list.is_null() {
                return Err(format!("no enabled input source {id}"));
            }
            let sources: CFArray<CFType> = CFArray::wrap_under_create_rule(list);
            let source = sources.get(0).ok_or_else(|| format!("no enabled input source {id}"))?;
            match TISSelectInputSource(source.as_CFTypeRef()) {
                0 => Ok(()),
                status => Err(format!("cannot select input source {id}: status {status}")),
            }
        }
    }
}

/// Id of the current keyboard input source, when the platform has one.
#[tauri::command]
pub fn input_source_current() -> Option<String> {
    #[cfg(target_os = "macos")]
    return macos::current();
    #[cfg(not(target_os = "macos"))]
    return None;
}

/// Id of the English input source new tabs start with (F9-2).
#[tauri::command]
pub fn input_source_english() -> Option<String> {
    #[cfg(target_os = "macos")]
    return macos::english();
    #[cfg(not(target_os = "macos"))]
    return None;
}

/// Selects the keyboard input source with the given id.
#[tauri::command]
pub fn input_source_select(id: String) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    return macos::select(&id);
    #[cfg(not(target_os = "macos"))]
    return Err(format!("cannot select input source {id} on this platform"));
}
