//! Fonts, icons and pictures. All inside the program, so there is nothing to lose.

use std::borrow::Cow;

use gpui_kit::{App, AssetSource, Result, SharedString};

pub struct Assets;

macro_rules! files {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../assets/", $name)))),*]
    };
}

const FILES: &[(&str, &[u8])] = files![
    "logo.svg", "logo-large.svg", "cards-light.png", "cards-dark.png", "shadows-light.png", "shadows-dark.png", "noise-light.png", "noise-dark.png", "window-system.png",
    "icons/arrow-left.svg", "icons/check.svg", "icons/circle-check.svg", "icons/copy.svg", "icons/loader-circle.svg", "icons/minus.svg",
    "icons/octagon-x.svg", "icons/plus.svg", "icons/rotate-cw.svg", "icons/save.svg", "icons/square.svg", "icons/triangle-alert.svg", "icons/x.svg",
    "icons/thin-minus.svg", "icons/thin-restore.svg", "icons/thin-square.svg", "icons/thin-x.svg",
];

const FONTS: &[(&str, &[u8])] = files![
    "fonts/Geist-Regular.ttf", "fonts/Geist-Medium.ttf", "fonts/Geist-SemiBold.ttf", "fonts/Geist-Bold.ttf", "fonts/Geist-ExtraBold.ttf",
    "fonts/Geist-Italic.ttf", "fonts/Geist-SemiBoldItalic.ttf", "fonts/GeistMono-Regular.ttf", "fonts/2mdTight-Bold.ttf", "fonts/2mdTighter-Bold.ttf",
    "fonts/2mdCaps-Bold.ttf", "fonts/2mdCaps-Medium.ttf", "fonts/2mdCode-SemiBold.ttf",
];

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(FILES.iter().find(|(name, _)| *name == path).map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(FILES.iter().filter(|(name, _)| name.starts_with(path)).map(|(name, _)| (*name).into()).collect())
    }
}

pub fn add_fonts(cx: &App) -> Result<()> {
    cx.text_system().add_fonts(FONTS.iter().map(|(_, bytes)| Cow::Borrowed(*bytes)).collect())
}
