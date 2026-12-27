//! 2md: turns documents into Markdown. The window is made with GPUI, and `2md-helper.exe` does the converting.

// Prevents an extra console window on Windows.
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod ai_apps;
mod apps_page;
mod assets;
mod changelog;
mod dirs;
mod document;
#[cfg(feature = "driver")]
mod driven;
mod files;
mod files_page;
mod glass;
mod helper;
mod lazy;
mod pages;
mod preferences;
mod private;
mod results;
mod ringed;
mod settings_page;
mod shell;
mod system;
mod theme;
mod wallpaper;
mod widgets;

use gpui_kit::*;

use crate::shell::Shell;

/// For the installer: these run without opening a window.
fn run_setup_step(args: &[String]) -> bool {
    let has = |name: &str| args.iter().any(|arg| arg == name);
    if has("--disconnect-all") {
        ai_apps::disconnect_all(has("--forget"));
    } else if has("--reconnect") {
        if let Ok(helper) = helper::path() {
            ai_apps::reconnect(&ai_apps::Server { helper });
        }
    } else {
        return false;
    }
    true
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if run_setup_step(&args) {
        return;
    }
    // Two windows could overwrite each other's settings. Test copies have their own.
    if dirs::test_home().is_none() && !system::is_only_one() {
        return;
    }
    gpui_kit::application().with_assets(assets::Assets).run(|cx| {
        gpui_kit::init(cx);
        let _ = assets::add_fonts(cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(1000.), px(680.)), cx)),
            window_min_size: Some(size(px(720.), px(480.))),
            titlebar: Some(TitlebarOptions { title: Some(system::TITLE.into()), appears_transparent: true, ..Default::default() }),
            focus: cfg!(not(feature = "driver")),
            app_id: Some("app.2md.desktop".into()),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            // As large as people chose for text in Windows.
            window.set_rem_size(px(16. * system::text_scale()));
            window.on_window_should_close(cx, |_, cx| {
                cx.quit();
                true
            });
            #[cfg(feature = "driver")]
            driven::drop_files(window, cx);
            cx.new(|cx| Shell::new(window, cx))
        })
        .detach_and_log_err(cx);
        // A test must not get in the way of the person at this computer.
        if cfg!(not(feature = "driver")) {
            cx.activate(true);
        }
    });
}
