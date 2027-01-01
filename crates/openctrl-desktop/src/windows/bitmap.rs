//! A picture as the clipboard and the printers of Windows want it: no file, but a header and the pixels behind it, from the lowest
//! line to the highest.

use super::pixels::Pixels;

/// The one with opacity. Some office apps take it, and a picture with round corners keeps them.
const NEW_HEADER: u32 = 124;
const OLD_HEADER: u32 = 40;
/// The colors are where the masks say.
const WITH_MASKS: u32 = 3;
/// "sRGB", as Windows writes it.
const S_RGB: u32 = 0x7352_4742;
/// The colors of a picture should look right rather than be exact.
const FOR_PICTURES: u32 = 4;

pub struct Bitmap {
    pixels: Pixels,
    /// Pixels for each meter, across and down. A text app makes a picture of a sharp display half as large by it.
    density: (u32, u32),
}

impl Bitmap {
    /// Nothing if this is no PNG that can be read.
    pub fn read(png: &[u8]) -> Option<Bitmap> {
        let (pixels, density) = Pixels::with_opacity(png)?;
        Some(Bitmap { pixels, density })
    }

    pub fn size(&self) -> (u32, u32) {
        // No picture that could be read is larger.
        let size = [self.pixels.width, self.pixels.height].map(|it| u32::try_from(it).unwrap_or(0));
        (size[0], size[1])
    }

    /// Nothing if it is larger than the header can say.
    fn header(&self, length: u32, bits: u16, compression: u32, bytes: usize) -> Option<Vec<u8>> {
        let (width, height) = (self.size().0, self.size().1);
        let signed = |it: u32| i32::try_from(it).ok();
        let density = [self.density.0, self.density.1].map(|it| signed(it).unwrap_or(0));
        let mut header = Vec::with_capacity(length as usize + bytes);
        header.extend(length.to_le_bytes());
        header.extend(signed(width)?.to_le_bytes());
        header.extend(signed(height)?.to_le_bytes());
        header.extend(1_u16.to_le_bytes());
        header.extend(bits.to_le_bytes());
        header.extend(compression.to_le_bytes());
        header.extend(u32::try_from(bytes).ok()?.to_le_bytes());
        header.extend(density[0].to_le_bytes());
        header.extend(density[1].to_le_bytes());
        // No list of colors.
        header.extend([0; 8]);
        Some(header)
    }

    /// With opacity, four bytes for each pixel.
    pub fn with_opacity(&self) -> Option<Vec<u8>> {
        let bytes = self.pixels.bytes.len();
        let mut all = self.header(NEW_HEADER, 32, WITH_MASKS, bytes)?;
        for mask in [0x00ff_0000_u32, 0x0000_ff00, 0x0000_00ff, 0xff00_0000] {
            all.extend(mask.to_le_bytes());
        }
        all.extend(S_RGB.to_le_bytes());
        // Nine numbers for the ends of the colors and three for their brightness, which count only for other kinds of color.
        all.extend([0; 48]);
        all.extend(FOR_PICTURES.to_le_bytes());
        // No profile.
        all.extend([0; 12]);
        for line in self.lines() {
            for pixel in line.as_chunks::<4>().0 {
                // An app that does not know of opacity shows a white corner then, and no black one.
                all.extend(if pixel[3] == 0 {
                    [255, 255, 255, 0]
                } else {
                    *pixel
                });
            }
        }
        Some(all)
    }

    /// On white, three bytes for each pixel. Every app and every printer knows this one.
    pub fn flat(&self) -> Option<Vec<u8>> {
        let line = self
            .pixels
            .width
            .checked_mul(3)?
            .checked_next_multiple_of(4)?;
        let bytes = line.checked_mul(self.pixels.height)?;
        let mut all = self.header(OLD_HEADER, 24, 0, bytes)?;
        for from in self.lines() {
            let start = all.len();
            for pixel in from.as_chunks::<4>().0 {
                let opacity = u32::from(pixel[3]);
                let on_white = |color: u8| {
                    let mixed = u32::from(color) * opacity + 255 * (255 - opacity);
                    ((mixed + 127) / 255) as u8
                };
                all.extend([on_white(pixel[0]), on_white(pixel[1]), on_white(pixel[2])]);
            }
            all.resize(start + line, 0);
        }
        Some(all)
    }

    /// What stands before the pixels of [`Bitmap::flat`].
    pub const fn length_of_header() -> usize {
        OLD_HEADER as usize
    }

    /// A quarter turn to the right, so that what was on the left is at the top.
    pub fn turned(&self) -> Bitmap {
        let (width, height) = (self.pixels.width, self.pixels.height);
        let (all, _) = self.pixels.bytes.as_chunks::<4>();
        let mut bytes = Vec::with_capacity(self.pixels.bytes.len());
        for column in 0..width {
            for row in (0..height).rev() {
                bytes.extend(all[row * width + column]);
            }
        }
        Bitmap {
            pixels: Pixels {
                width: height,
                height: width,
                bytes,
            },
            density: (self.density.1, self.density.0),
        }
    }

    fn lines(&self) -> impl Iterator<Item = &[u8]> {
        self.pixels.bytes.chunks_exact(self.pixels.width * 4).rev()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use png::{BitDepth, ColorType, Encoder, PixelDimensions, Unit};

    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    const HALF: [u8; 4] = [0, 0, 0, 128];
    const CLEAR: [u8; 4] = [9, 9, 9, 0];

    fn png(width: u32, pixels: &[[u8; 4]], density: Option<u32>) -> Vec<u8> {
        let mut png = Vec::new();
        let height = u32::try_from(pixels.len()).unwrap() / width;
        let mut encoder = Encoder::new(&mut png, width, height);
        encoder.set_color(ColorType::Rgba);
        encoder.set_depth(BitDepth::Eight);
        encoder.set_pixel_dims(density.map(|it| PixelDimensions {
            xppu: it,
            yppu: it,
            unit: Unit::Meter,
        }));
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(pixels.as_flattened()).unwrap();
        writer.finish().unwrap();
        png
    }

    fn number(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn the_new_kind_keeps_the_opacity() {
        let png = png(3, &[RED, BLUE, HALF, CLEAR, RED, RED], Some(5669));
        let all = Bitmap::read(&png).unwrap().with_opacity().unwrap();
        assert_eq!(all.len(), 124 + 6 * 4);
        let head = [0, 4, 8, 16, 20, 24, 28].map(|at| number(&all, at));
        assert_eq!(head, [124, 3, 2, 3, 24, 5669, 5669]);
        assert_eq!(number(&all, 12), 1 | 32 << 16);
        let masks = [40, 44, 48, 52].map(|at| number(&all, at));
        assert_eq!(masks, [0xff_0000, 0xff00, 0xff, 0xff00_0000]);
        assert_eq!(&all[56..60], b"BGRs");
        assert_eq!(number(&all, 108), 4);
        // The lowest line first, as blue, green, red and opacity.
        assert_eq!(all[124..132], [255, 255, 255, 0, 0, 0, 255, 255]);
        assert_eq!(
            all[136..148],
            [0, 0, 255, 255, 255, 0, 0, 255, 0, 0, 0, 128]
        );
    }

    #[test]
    fn the_old_kind_is_on_white_and_its_lines_end_at_four_bytes() {
        let png = png(3, &[RED, BLUE, HALF, CLEAR, RED, RED], None);
        let all = Bitmap::read(&png).unwrap().flat().unwrap();
        assert_eq!(all.len(), 40 + 2 * 12);
        let head = [0, 4, 8, 16, 20, 24].map(|at| number(&all, at));
        assert_eq!(head, [40, 3, 2, 0, 24, 0]);
        assert_eq!(number(&all, 12), 1 | 24 << 16);
        assert_eq!(all[40..52], [255, 255, 255, 0, 0, 255, 0, 0, 255, 0, 0, 0]);
        assert_eq!(all[52..64], [0, 0, 255, 255, 0, 0, 127, 127, 127, 0, 0, 0]);
    }

    #[test]
    fn a_turned_one_has_its_left_side_at_the_top() {
        let picture = Bitmap::read(&png(2, &[RED, BLUE, HALF, CLEAR], None)).unwrap();
        let turned = picture.turned();
        let order: Vec<u8> = turned.pixels.bytes.chunks(4).map(|it| it[3]).collect();
        assert_eq!(order, [128, 255, 0, 255]);
        let long = Bitmap::read(&png(3, &[RED; 3], None)).unwrap().turned();
        assert_eq!(long.size(), (1, 3));
        let same = (0..4).fold(picture.turned(), |it, _| it.turned());
        assert_eq!(same.pixels, picture.turned().pixels);
    }

    #[test]
    fn what_is_no_picture_is_none() {
        assert!(Bitmap::read(b"").is_none());
        assert!(Bitmap::read(b"\x89PNG\r\n\x1a\n").is_none());
        let cut = png(1, &[RED], None);
        assert!(Bitmap::read(&cut[..cut.len() / 2]).is_none());
    }
}
