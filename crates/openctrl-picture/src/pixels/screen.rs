//! Pixels as a window wants them.

use super::bands::in_bands;
use tiny_skia::Pixmap;

/// Blue before red, and colors that are not weakened by what can be seen through.
pub fn for_a_window(picture: Pixmap) -> Vec<u8> {
    let row = picture.width() as usize * 4;
    let mut bytes = picture.take();
    in_bands(&mut bytes, row, |_, rows| {
        for pixel in rows.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
            let seen = u16::from(pixel[3]);
            if seen == 255 {
                continue;
            }
            for part in &mut pixel[..3] {
                let full = (u16::from(*part) * 255 + seen / 2).checked_div(seen);
                *part = full.unwrap_or(0).min(255) as u8;
            }
        }
    });
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_reach_the_screen_as_they_are() {
        let mut picture = Pixmap::new(3, 1).unwrap();
        // Red, half a green as the picture keeps it, and nothing.
        let pixels = [255, 0, 0, 255, 0, 100, 0, 128, 0, 0, 0, 0];
        picture.data_mut().copy_from_slice(&pixels);
        let drawn = for_a_window(picture);
        assert_eq!(drawn, [0, 0, 255, 255, 0, 199, 0, 128, 0, 0, 0, 0]);
    }
}
