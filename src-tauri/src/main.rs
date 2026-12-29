#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // v10: headless modes for the scheduled-cleanup systemd timer.
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--clean-safe") {
        std::process::exit(omauninstaller_lib::run_clean_safe());
    }
    if args.iter().any(|a| a == "--clean-due-notify") {
        std::process::exit(omauninstaller_lib::run_clean_due_notify());
    }
    omauninstaller_lib::run()
}
