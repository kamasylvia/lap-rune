// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

fn main() {
    // Desktop app is the explicit live-filesystem owner; headless bridge calls
    // must use LAP_RUNE_FS_SANDBOX_ROOT instead.
    if std::env::var_os("LAP_RUNE_FS_SANDBOX_ROOT").is_none() {
        // SAFETY: called once at process start before threads are spawned.
        unsafe { std::env::set_var("LAP_RUNE_ALLOW_LIVE_FS", "1"); }
    }
    lap_rune::run();
}
