//! Reads a picture that somebody else has made. It can be broken, or made to do harm, so its size is checked before there is any
//! memory for it.

use crate::pixels::{new_picture, turned};
use image::ImageDecoder;
use image::codecs::jpeg::JpegDecoder;
use image::metadata::Orientation;
use openctrl_core::editor::Turn;
use std::io::Cursor;
use tiny_skia::{ColorU8, Pixmap};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG: &[u8] = b"\xff\xd8\xff";

/// A PNG or a JPEG. Nothing if it cannot be read as a whole, or if it is larger than any display.
pub fn read(bytes: &[u8]) -> Option<Pixmap> {
    if bytes.starts_with(PNG) {
        read_png(bytes)
    } else if bytes.starts_with(JPEG) {
        read_jpeg(bytes)
    } else {
        None
    }
}

fn read_png(bytes: &[u8]) -> Option<Pixmap> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    let mut reader = decoder.read_info().ok()?;
    let (width, height) = reader.info().size();
    let mut picture = new_picture(width, height)?;
    let mut data = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut data).ok()?;
    // A file with several pictures may begin with a smaller one.
    if (frame.width, frame.height) != (width, height) {
        return None;
    }
    let cells = frame.color_type.samples();
    fill(&mut picture, &data, cells)?;
    Some(picture)
}

fn read_jpeg(bytes: &[u8]) -> Option<Pixmap> {
    if !has_an_end(bytes) {
        return None;
    }
    let mut decoder = JpegDecoder::new(Cursor::new(bytes)).ok()?;
    let (width, height) = decoder.dimensions();
    let mut picture = new_picture(width, height)?;
    let held = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let cells = usize::from(decoder.color_type().bytes_per_pixel());
    let mut data = vec![0; usize::try_from(decoder.total_bytes()).ok()?];
    decoder.read_image(&mut data).ok()?;
    fill(&mut picture, &data, cells)?;
    upright(picture, held)
}

/// The library would fill up with gray what is missing of a file, and nobody would know that it is broken.
fn has_an_end(bytes: &[u8]) -> bool {
    const SCAN: u8 = 0xda;
    const END: [u8; 2] = [0xff, 0xd9];
    // The notes before the pixels may hold a small picture with an end of its own, so they are passed over.
    let mut rest = bytes.get(2..).unwrap_or_default();
    while let [0xff, kind, high, low, ..] = *rest {
        if kind == SCAN {
            return rest.windows(2).any(|two| two == END);
        }
        // Any number of these may stand before a part.
        let long = if kind == 0xff {
            1
        } else {
            2 + usize::from(u16::from_be_bytes([high, low]))
        };
        rest = rest.get(long..).unwrap_or_default();
    }
    false
}

/// Gray, gray with see-through, color, or color with see-through: 1 to 4 cells for each pixel.
fn fill(picture: &mut Pixmap, data: &[u8], cells: usize) -> Option<()> {
    if !(1..=4).contains(&cells) || data.len() < picture.pixels().len() * cells {
        return None;
    }
    for (pixel, cells) in picture
        .pixels_mut()
        .iter_mut()
        .zip(data.chunks_exact(cells))
    {
        let color = match *cells {
            [gray] => ColorU8::from_rgba(gray, gray, gray, 255),
            [gray, alpha] => ColorU8::from_rgba(gray, gray, gray, alpha),
            [red, green, blue] => ColorU8::from_rgba(red, green, blue, 255),
            [red, green, blue, alpha] => ColorU8::from_rgba(red, green, blue, alpha),
            _ => return None,
        };
        *pixel = color.premultiply();
    }
    Some(())
}

/// A camera saves a picture as it was held, and a note that says how to turn it.
fn upright(picture: Pixmap, held: Orientation) -> Option<Pixmap> {
    let turns: &[Turn] = match held {
        Orientation::NoTransforms => &[],
        Orientation::Rotate90 => &[Turn::Right],
        Orientation::Rotate180 => &[Turn::MirrorAcross, Turn::MirrorDown],
        Orientation::Rotate270 => &[Turn::Left],
        Orientation::FlipHorizontal => &[Turn::MirrorAcross],
        Orientation::FlipVertical => &[Turn::MirrorDown],
        Orientation::Rotate90FlipH => &[Turn::Right, Turn::MirrorAcross],
        Orientation::Rotate270FlipH => &[Turn::Left, Turn::MirrorAcross],
    };
    turns
        .iter()
        .try_fold(picture, |picture, turn| turned(&picture, *turn))
}
