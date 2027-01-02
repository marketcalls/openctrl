//! The bytes of a saved picture, and its name.
//!
//! A file holds the pixels that can be seen, and how big a point is. It says nothing about the person, the computer or the time.

mod name;
mod pdf;
mod read;

use crate::pixels::{crop, resized, sane};
use image::codecs::jpeg::{JpegEncoder, PixelDensity};
use image::{ExtendedColorType, ImageEncoder};
use openctrl_core::editor::Area;
use png::{
    BitDepth, ColorType, DeflateCompression, Filter, PixelDimensions, SrgbRenderingIntent, Unit,
};
use tiny_skia::Pixmap;

pub use name::name;
pub use pdf::pdf;
pub use read::{read, scale};

/// A point is this part of an inch.
const POINTS_IN_AN_INCH: f32 = 72.0;
const INCH_IN_METERS: f32 = 0.0254;
/// Packing harder takes three times as long and saves only a few percent.
const SMALL: DeflateCompression = DeflateCompression::Level(4);

/// `scale` says how many pixels a point has, so that other programs show it in its real size.
pub fn png(picture: &Pixmap, scale: f32) -> Option<Vec<u8>> {
    packed(picture, scale, SMALL)
}

/// The same pixels, ten times as quick and in a file twice as large. For one that only openctrl reads.
pub fn quick_png(picture: &Pixmap, scale: f32) -> Option<Vec<u8>> {
    packed(picture, scale, DeflateCompression::FdeflateUltraFast)
}

fn packed(picture: &Pixmap, scale: f32, packing: DeflateCompression) -> Option<Vec<u8>> {
    if picture.pixels().iter().all(|pixel| pixel.alpha() == 255) {
        return png_of(picture, ColorType::Rgb, &on_white(picture), scale, packing);
    }
    let mut data = Vec::with_capacity(picture.data().len());
    for pixel in picture.pixels() {
        let color = pixel.demultiply();
        data.extend([color.red(), color.green(), color.blue(), color.alpha()]);
    }
    png_of(picture, ColorType::Rgba, &data, scale, packing)
}

fn png_of(
    picture: &Pixmap,
    color: ColorType,
    data: &[u8],
    scale: f32,
    packing: DeflateCompression,
) -> Option<Vec<u8>> {
    let dots = (POINTS_IN_AN_INCH * sound_scale(scale) / INCH_IN_METERS).round() as u32;
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, picture.width(), picture.height());
    encoder.set_color(color);
    encoder.set_depth(BitDepth::Eight);
    encoder.set_deflate_compression(packing);
    encoder.set_filter(Filter::Adaptive);
    encoder.set_source_srgb(SrgbRenderingIntent::Perceptual);
    encoder.set_pixel_dims(Some(PixelDimensions {
        xppu: dots,
        yppu: dots,
        unit: Unit::Meter,
    }));
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(data).ok()?;
    writer.finish().ok()?;
    Some(bytes)
}

/// What can be seen through becomes white. `quality` goes from 1 to 100.
pub fn jpeg(picture: &Pixmap, quality: u8, scale: f32) -> Option<Vec<u8>> {
    let dots = (POINTS_IN_AN_INCH * sound_scale(scale)).round() as u16;
    let mut bytes = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut bytes, quality.clamp(1, 100));
    encoder.set_pixel_density(PixelDensity::dpi(dots));
    encoder
        .write_image(
            &on_white(picture),
            picture.width(),
            picture.height(),
            ExtendedColorType::Rgb8,
        )
        .ok()?;
    Some(bytes)
}

/// For a list of pictures: at most so large, and never larger than it is. Of a long page only the beginning, because all of it would be
/// a thin line.
pub fn small(picture: &Pixmap, width: u32, height: u32) -> Option<Pixmap> {
    const LONG: u32 = 2;
    let top = picture.width().saturating_mul(LONG).max(height);
    let beginning = (picture.height() > top).then(|| {
        let area = Area {
            x: 0.0,
            y: 0.0,
            width: picture.width() as f32,
            height: top as f32,
        };
        crop(picture, area)
    });
    let picture = beginning.as_ref().map_or(Some(picture), Option::as_ref)?;
    let (wide, high) = (picture.width() as f32, picture.height() as f32);
    let zoom = (width as f32 / wide).min(height as f32 / high).min(1.0);
    let side = |all: f32| ((all * zoom).round() as u32).max(1);
    resized(picture, side(wide), side(high))
}

/// Red, green and blue of every pixel, as it looks on white paper.
fn on_white(picture: &Pixmap) -> Vec<u8> {
    let mut data = Vec::with_capacity(picture.pixels().len() * 3);
    for pixel in picture.pixels() {
        let white = 255 - pixel.alpha();
        let seen = [pixel.red(), pixel.green(), pixel.blue()];
        data.extend(seen.map(|color| color.saturating_add(white)));
    }
    data
}

/// How many pixels a point has. One, if somebody gives a number that says nothing.
fn sound_scale(scale: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        sane(scale, 0.25, 16.0)
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests;
