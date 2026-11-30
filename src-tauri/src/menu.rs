//! The macOS menu bar.
//!
//! Tauri's default menu binds ⌘W to "Close Window". Quas uses ⌘W to close a
//! tab (docs/decisions/0002-keyboard-ownership.md), so it builds its own menu
//! without that item. The Edit menu stays: its items are what make ⌘C, ⌘V and
//! the other editing shortcuts work in the webview.
//!
//! The View menu carries the sidebar's, the tab groups', zooming's, text
//! and UI size's and the key bar's shortcuts (F14, F27, F28, F31, F32,
//! F19), so they show where macOS users look for them.
//! Choosing an item, or pressing its key, sends the item's id to the page as
//! a `menu` event.
//!
//! Settings… (`⌘,`) opens Settings over the window (F52), in development
//! builds until Settings has a first section.
//!
//! Quit is Quas's own item rather than the predefined one, which ends the
//! app at once: Quas asks first when programs run in its terminals (F26).

use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Runtime};

/// Id of the Quit item, which the app handles itself.
pub const QUIT: &str = "quit";
/// Id of the Settings item, which opens Settings in the page (F52-1).
pub const SETTINGS: &str = "settings";

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    without_dictation();
    let about = PredefinedMenuItem::about(app, None, None)?;
    // Settings is in development builds only until it has a first section
    // (F52-1, ADR 0014).
    let settings = cfg!(debug_assertions)
        .then(|| Ok::<_, tauri::Error>((MenuItem::with_id(app, SETTINGS, "Settings…", true, Some("Cmd+Comma"))?, PredefinedMenuItem::separator(app)?)))
        .transpose()?;
    let rest = [
        PredefinedMenuItem::separator(app)?,
        PredefinedMenuItem::services(app, None)?,
        PredefinedMenuItem::separator(app)?,
        PredefinedMenuItem::hide(app, None)?,
        PredefinedMenuItem::hide_others(app, None)?,
        PredefinedMenuItem::show_all(app, None)?,
        PredefinedMenuItem::separator(app)?,
    ];
    let quit = MenuItem::with_id(app, QUIT, "Quit Quas", true, Some("CmdOrCtrl+Q"))?;
    let mut items: Vec<&dyn IsMenuItem<R>> = vec![&about];
    if let Some((settings, separator)) = &settings {
        items.push(separator);
        items.push(settings);
    }
    items.extend(rest.iter().map(|item| item as &dyn IsMenuItem<R>));
    items.push(&quit);
    let app_menu = Submenu::with_items(app, "Quas", true, &items)?;
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;
    let view = Submenu::with_items(
        app,
        "View",
        true,
        &[
            &MenuItem::with_id(app, "toggle-sidebar", "Toggle Sidebar", true, Some("Cmd+B"))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "sidebar-narrower", "Narrower Sidebar", true, Some("Cmd+BracketLeft"))?,
            &MenuItem::with_id(app, "sidebar-wider", "Wider Sidebar", true, Some("Cmd+BracketRight"))?,
            &MenuItem::with_id(app, "sidebar-default", "Default Sidebar Width", true, Some("Cmd+Backslash"))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "split-left", "Move Split Left", true, Some("Alt+Cmd+BracketLeft"))?,
            &MenuItem::with_id(app, "split-right", "Move Split Right", true, Some("Alt+Cmd+BracketRight"))?,
            &MenuItem::with_id(app, "split-even", "Even Split", true, Some("Alt+Cmd+Backslash"))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "zoom-tab", "Zoom Tab", true, Some("Shift+Cmd+Enter"))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "text-bigger", "Bigger Text", true, Some("Cmd+Equal"))?,
            &MenuItem::with_id(app, "text-smaller", "Smaller Text", true, Some("Cmd+Minus"))?,
            &MenuItem::with_id(app, "text-actual", "Actual Size", true, Some("Cmd+0"))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "ui-bigger", "Bigger UI", true, Some("Alt+Cmd+Equal"))?,
            &MenuItem::with_id(app, "ui-smaller", "Smaller UI", true, Some("Alt+Cmd+Minus"))?,
            &MenuItem::with_id(app, "ui-actual", "Actual UI Size", true, Some("Alt+Cmd+0"))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "toggle-keybar", "Toggle Key Bar", true, Some("Alt+Cmd+Slash"))?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::maximize(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::fullscreen(app, None)?,
        ],
    )?;
    Menu::with_items(app, &[&app_menu, &edit, &view, &window])
}

/// Keeps macOS from adding Start Dictation… to the Edit menu, as it does
/// to every Edit menu: what is dictated reaches no terminal (F14-7). Set
/// in the registration domain, so nothing is written to Quas's defaults.
#[cfg(target_os = "macos")]
fn without_dictation() {
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSDictionary, NSNumber, NSString, NSUserDefaults};
    let key = NSString::from_str("NSDisabledDictationMenuItem");
    let yes = NSNumber::new_bool(true);
    let value: &AnyObject = &yes;
    let defaults = NSDictionary::<NSString, AnyObject>::from_slices(&[&*key], &[value]);
    // SAFETY: a dictionary of property list objects, as registerDefaults: takes.
    unsafe { NSUserDefaults::standardUserDefaults().registerDefaults(&defaults) };
}

#[cfg(not(target_os = "macos"))]
fn without_dictation() {}

/// Takes AutoFill out of the Edit menu, which macOS adds to every Edit
/// menu as it installs the menu bar, by its identifier rather than its
/// title, which follows the system's language (F14-7). Runs on the main
/// thread once the app is ready, the item added by then.
#[cfg(target_os = "macos")]
pub fn without_autofill() {
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2_foundation::NSString;
    let autofill = NSString::from_str("_NSMenuItemAutoFillIdentifier");
    // SAFETY: on the main thread, the shared application's menu bar and its
    // menus, each item checked for nil before use.
    unsafe {
        let Some(class) = AnyClass::get(c"NSApplication") else { return };
        let app: *mut AnyObject = msg_send![class, sharedApplication];
        let bar: *mut AnyObject = msg_send![app, mainMenu];
        if bar.is_null() {
            return;
        }
        let menus: isize = msg_send![bar, numberOfItems];
        for i in 0..menus {
            let item: *mut AnyObject = msg_send![bar, itemAtIndex: i];
            let menu: *mut AnyObject = msg_send![item, submenu];
            if menu.is_null() {
                continue;
            }
            let count: isize = msg_send![menu, numberOfItems];
            for index in (0..count).rev() {
                let entry: *mut AnyObject = msg_send![menu, itemAtIndex: index];
                let identifier: *mut NSString = msg_send![entry, identifier];
                if !identifier.is_null() && (*identifier).isEqualToString(&autofill) {
                    let _: () = msg_send![menu, removeItemAtIndex: index];
                }
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn without_autofill() {}
