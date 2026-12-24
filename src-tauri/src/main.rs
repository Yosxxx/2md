// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // The uninstaller runs this, so Claude is not left pointing at a missing program.
    if std::env::args().any(|arg| arg == "--disconnect-all") {
        doc2md_lib::disconnect_all();
        return;
    }
    doc2md_lib::run()
}
