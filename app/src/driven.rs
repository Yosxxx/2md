//! Only in test builds. Drops the files of TWOMD_ADD on the window, with the same events as from Windows.

use std::time::Duration;

use gpui_kit::*;

pub fn drop_files(window: &mut Window, cx: &mut App) {
    let Some(files) = std::env::var_os("TWOMD_ADD") else { return };
    let paths = ExternalPaths(std::env::split_paths(&files).collect());
    let position = point(px(300.), px(300.));
    let events = [FileDropEvent::Entered { position, paths }, FileDropEvent::Pending { position }, FileDropEvent::Submit { position }];
    window
        .spawn(cx, async move |cx| {
            for event in events {
                // Long enough to see what the window shows meanwhile.
                cx.background_executor().timer(Duration::from_millis(500)).await;
                let _ = cx.update(|window, cx| window.dispatch_event(PlatformInput::FileDrop(event), cx));
            }
        })
        .detach();
}
