// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // The hooks an agent tab passes run this executable as `quas-app hook`
    // (docs/decisions/0010-hooks-passed-at-launch.md): forward and exit
    // before any of the app starts.
    if std::env::args().nth(1).as_deref() == Some("hook") {
        return quas_app_lib::forward_hook();
    }
    quas_app_lib::run()
}
