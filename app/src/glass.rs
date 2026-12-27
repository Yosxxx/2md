//! The wallpaper, blurred, behind everything else. It stays where the real one is while the window moves, which makes
//! the window look like frosted glass. A tint makes text readable, and a haze and a grain make it matte.

use std::sync::Arc;

use gpui_kit::RenderImage;
use image::imageops::{self, FilterType};
use image::{Frame, RgbImage, Rgba, RgbaImage};

use crate::theme::Look;
use crate::wallpaper;

/// Small on purpose: stretched over the whole screen, it is already half blurred.
const WIDTH: u32 = 192;
const BLUR: f32 = 7.0;

/// The grey levels that the wallpaper is spread over. Any picture then has visible shapes, and text stays readable.
const DARKEST: f32 = 45.0;
const LIGHTEST: f32 = 205.0;
/// More than this turns the noise of an almost black picture into stains.
const STRONGEST: f32 = 5.0;

/// Without this, the glass over a nearly black or nearly white wallpaper is just a flat colour.
fn even_out(picture: &mut RgbImage) {
    let mut levels: Vec<f32> = picture.pixels().map(|p| 0.21 * f32::from(p[0]) + 0.72 * f32::from(p[1]) + 0.07 * f32::from(p[2])).collect();
    levels.sort_by(f32::total_cmp);
    let low = levels[(levels.len() as f32 * 0.02) as usize];
    let high = levels[(levels.len() as f32 * 0.98) as usize];
    let strength = ((LIGHTEST - DARKEST) / (high - low).max(1.0)).min(STRONGEST);
    // The middle of the picture stays as light or dark as it was, as far as that fits.
    let reach = (high - low) * strength / 2.0;
    let middle = ((low + high) / 2.0).max(DARKEST + reach).min(LIGHTEST - reach);
    for value in picture.iter_mut() {
        *value = ((f32::from(*value) - (low + high) / 2.0) * strength + middle).round().clamp(0.0, 255.0) as u8;
    }
}

/// The wallpaper as Windows shows it on a screen of this shape, blurred. Reading a large picture takes a moment.
pub fn blurred(width: f32, height: f32) -> Option<RgbImage> {
    let picture = image::load_from_memory(&wallpaper::read()?).ok()?.to_rgb8();
    let (wide, high) = (WIDTH, (WIDTH as f32 * height / width).round().clamp(1.0, 2000.0) as u32);
    // Fills the screen like Windows does, and a little more, so the blur has no pale edges.
    let extra = BLUR * 4.0;
    let fit = ((wide as f32 + extra) / picture.width() as f32).max((high as f32 + extra) / picture.height() as f32);
    let size = ((picture.width() as f32 * fit).round() as u32, (picture.height() as f32 * fit).round() as u32);
    let picture = imageops::resize(&picture, size.0.max(wide), size.1.max(high), FilterType::Triangle);
    let picture = imageops::blur(&picture, BLUR);
    let mut picture = imageops::crop_imm(&picture, (picture.width() - wide) / 2, (picture.height() - high) / 2, wide, high).to_image();
    even_out(&mut picture);
    Some(picture)
}

/// The picture with the colours of the theme over it, ready to be stretched over the screen.
pub fn tinted(picture: &RgbImage, look: &Look) -> Arc<RenderImage> {
    let filter = |pixel: &image::Rgb<u8>| {
        let mut colour = [0, 1, 2].map(|part| f32::from(pixel[part]) / 255.0);
        for value in &mut colour {
            *value = ((*value - 0.5) * look.contrast + 0.5).clamp(0.0, 1.0);
            *value = (*value * look.brightness).clamp(0.0, 1.0);
        }
        let grey = 0.213 * colour[0] + 0.715 * colour[1] + 0.072 * colour[2];
        colour.map(|value| (grey + (value - grey) * look.saturation).clamp(0.0, 1.0))
    };
    let picture = RgbaImage::from_fn(picture.width(), picture.height(), |x, y| {
        let colour = filter(picture.get_pixel(x, y));
        let part = |place: usize| {
            let below = look.background[place] + (colour[place] - look.background[place]) * look.wallpaper;
            ((below + (look.glass[place] - below) * look.glass[3]) * 255.0).round() as u8
        };
        // GPUI wants blue first.
        Rgba([part(2), part(1), part(0), 255])
    });
    Arc::new(RenderImage::new(vec![Frame::new(picture)]))
}

/// Light that falls on the glass from one side, for a window of this shape.
pub fn haze(width: f32, height: f32, look: &Look) -> Arc<RenderImage> {
    const SIZE: u32 = 96;
    let angle = 155f32.to_radians();
    let (dx, dy) = (angle.sin(), -angle.cos());
    let length = (width * dx).abs() + (height * dy).abs();
    let picture = RgbaImage::from_fn(SIZE, SIZE, |x, y| {
        let place = |value: u32, size: f32| ((value as f32 + 0.5) / SIZE as f32 - 0.5) * size;
        let along = ((place(x, width) * dx + place(y, height) * dy) / length + 0.5).clamp(0.0, 1.0);
        let [first, middle, last] = look.haze;
        let strength = if along < 0.5 { first + (middle - first) * along * 2.0 } else { middle + (last - middle) * (along - 0.5) * 2.0 };
        let [red, green, blue] = look.haze_colour;
        Rgba([blue, green, red, (strength * 255.0).round() as u8])
    });
    Arc::new(RenderImage::new(vec![Frame::new(picture)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_wallpaper_gets_visible_shapes() {
        for (low, high) in [(0u8, 6u8), (250, 255), (0, 255), (120, 121)] {
            let mut picture = RgbImage::from_fn(50, 50, |x, _| image::Rgb([low + ((high - low) as u32 * x / 49) as u8; 3]));
            even_out(&mut picture);
            let values = picture.pixels().map(|pixel| pixel[0]);
            let (least, most) = (values.clone().min().unwrap(), values.max().unwrap());
            assert!(least >= 30 && most <= 220, "{low}-{high}: {least}-{most}");
        }
    }
}
