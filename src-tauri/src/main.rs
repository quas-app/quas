// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // The hooks an agent tab passes run this executable as `quas-app hook`
    // (docs/decisions/0010-hooks-passed-at-launch.md): forward and exit
    // before any of the app starts.
    if std::env::args().nth(1).as_deref() == Some("hook") {
        return quas_app_lib::forward_hook();
    }
    // The status line an agent tab passes, passing Claude's usage on (F51).
    if std::env::args().nth(1).as_deref() == Some("status-line") {
        return quas_app_lib::status_line();
    }
    // quasd, which owns the terminals (F43), as the app starts it.
    if std::env::args().nth(1).as_deref() == Some("daemon") {
        return quas_app_lib::run_daemon();
    }
    quas_app_lib::run()
}
