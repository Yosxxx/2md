//! Colours and sizes. Navy, white and a little coral, from the logo.
//!
//! `glass` tints the blurred wallpaper behind everything, and `card`, `muted` and `border` are see-through too, so they
//! work on top of it. Never put those three on something that must hide what is below it.

use gpui_kit::{FontFeatures, BoxShadow, Hsla, Rems, point, px, rems, rgba};

/// All colours are written as red, green, blue and how solid they are.
fn colour(value: u32) -> Hsla {
    rgba(value).into()
}

/// A size that grows with the size of text that people chose in Windows.
pub fn r(pixels: f32) -> Rems {
    rems(pixels / 16.0)
}

pub const SANS: &str = "Geist";
pub const MONO: &str = "Geist Mono";
/// GPUI has no space between letters, so these are Geist with other widths.
pub const TIGHT: &str = "2md Tight";
pub const TIGHTER: &str = "2md Tighter";
pub const WIDE: &str = "2md Caps";
/// GPUI leaves these off on Windows: letters like "To" closer together, and joined ones like "fi".
pub fn features() -> FontFeatures {
    static ON: std::sync::LazyLock<FontFeatures> =
        std::sync::LazyLock::new(|| FontFeatures(std::sync::Arc::new(["kern", "liga", "calt", "mark"].map(|name| (name.to_string(), 1)).to_vec())));
    ON.clone()
}

/// Geist Mono, a little smaller than the text around it.
pub const CODE: &str = "2md Code";

#[derive(Clone)]
pub struct Look {
    pub dark: bool,
    pub solid: Hsla,
    pub foreground: Hsla,
    pub card: Hsla,
    pub popover: Hsla,
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub muted: Hsla,
    pub quiet: Hsla,
    pub accent: Hsla,
    pub status: Hsla,
    pub brand: Hsla,
    pub bad: Hsla,
    pub border: Hsla,
    pub input: Hsla,
    pub ring: Hsla,
    pub selection: Hsla,
    pub text: TextLook,

    // The glass, from 0 to 1.
    pub background: [f32; 3],
    pub glass: [f32; 4],
    pub wallpaper: f32,
    pub contrast: f32,
    pub brightness: f32,
    pub saturation: f32,
    pub haze: [f32; 3],
    pub haze_colour: [u8; 3],
    pub grain: f32,
}

/// Colours of a document.
#[derive(Clone)]
pub struct TextLook {
    pub title: Hsla,
    pub body: Hsla,
    pub quote: Hsla,
    pub quote_line: Hsla,
    pub bullet: Hsla,
    pub number: Hsla,
    pub code: Hsla,
    pub code_back: Hsla,
    pub head_line: Hsla,
    pub line: Hsla,
}

impl TextLook {
    pub fn light() -> Self {
        Self {
            title: colour(0x0f172aff),
            body: colour(0x314158ff),
            quote: colour(0x0f172aff),
            quote_line: colour(0xe2e8f0ff),
            bullet: colour(0xcad5e2ff),
            number: colour(0x62748eff),
            code: colour(0xe2e8f0ff),
            code_back: colour(0x1d293dff),
            head_line: colour(0xcad5e2ff),
            line: colour(0xe2e8f0ff),
        }
    }

    fn dark() -> Self {
        Self {
            title: colour(0xffffffff),
            body: colour(0xcad5e2ff),
            quote: colour(0xf1f5f9ff),
            quote_line: colour(0x314158ff),
            bullet: colour(0x45556cff),
            number: colour(0x90a1b9ff),
            code: colour(0xcad5e2ff),
            code_back: colour(0x00000080),
            head_line: colour(0x45556cff),
            line: colour(0x314158ff),
        }
    }
}

impl Look {
    pub fn new(dark: bool) -> Self {
        if dark { Self::dark() } else { Self::light() }
    }

    fn light() -> Self {
        Self {
            dark: false,
            solid: colour(0xf3f6fdff),
            foreground: colour(0x1b2436ff),
            card: colour(0xffffff99),
            popover: colour(0xffffffff),
            primary: colour(0x1b2436ff),
            on_primary: colour(0xffffffff),
            muted: colour(0x1b243612),
            quiet: colour(0x4a5672ff),
            accent: colour(0xe3e8f3ff),
            status: colour(0x2f55b8ff),
            brand: colour(0xe8472bff),
            bad: colour(0xa80f32ff),
            border: colour(0x1b243621),
            input: colour(0x1b24362e),
            ring: colour(0x2f55b8ff),
            selection: colour(0x2f55b840),
            text: TextLook::light(),
            background: [243.0 / 255.0, 246.0 / 255.0, 253.0 / 255.0],
            glass: [242.0 / 255.0, 247.0 / 255.0, 1.0, 0.58],
            wallpaper: 0.45,
            contrast: 0.35,
            brightness: 1.6,
            saturation: 2.6,
            haze: [0.60, 0.15, 0.35],
            haze_colour: [255, 255, 255],
            grain: 0.05,
        }
    }

    fn dark() -> Self {
        Self {
            dark: true,
            solid: colour(0x16223fff),
            foreground: colour(0xf4f6fbff),
            card: colour(0xffffff0e),
            popover: colour(0x1b2745ff),
            primary: colour(0xf4f6fbff),
            on_primary: colour(0x1b2436ff),
            muted: colour(0xffffff14),
            quiet: colour(0xb3bed6ff),
            accent: colour(0x2b395cff),
            status: colour(0x8fb4ffff),
            brand: colour(0xff6a4dff),
            bad: colour(0xffa3adff),
            border: colour(0xffffff1f),
            input: colour(0xffffff2e),
            ring: colour(0x8fb4ffff),
            selection: colour(0x8fb4ff4d),
            text: TextLook::dark(),
            background: [22.0 / 255.0, 34.0 / 255.0, 63.0 / 255.0],
            glass: [16.0 / 255.0, 27.0 / 255.0, 54.0 / 255.0, 0.70],
            wallpaper: 0.60,
            contrast: 1.0,
            brightness: 0.66,
            saturation: 1.4,
            haze: [0.10, 0.02, 0.06],
            haze_colour: [190, 208, 255],
            grain: 0.06,
        }
    }

    /// What is behind everything without a wallpaper.
    pub fn plain(&self) -> Hsla {
        let part = |place: usize| self.background[place] + (self.glass[place] - self.background[place]) * self.glass[3];
        gpui_kit::Rgba { r: part(0), g: part(1), b: part(2), a: 1. }.into()
    }

}

pub fn shadow(colour: Hsla, down: f32, blur: f32, spread: f32) -> BoxShadow {
    BoxShadow { color: colour, offset: point(px(0.), px(down)), blur_radius: px(blur), spread_radius: px(spread), inset: false }
}

/// The colour of a kind of file, as people know it from each program.
pub fn type_colour(kind: &str) -> Hsla {
    colour(match kind {
        "pdf" => 0xe7000bff,
        "docx" => 0x155dfcff,
        "xlsx" | "xls" | "csv" => 0x007a55ff,
        "pptx" => 0xca3500ff,
        _ => 0x45556cff,
    })
}

pub fn solid(value: u32) -> Hsla {
    colour(value << 8 | 0xff)
}
