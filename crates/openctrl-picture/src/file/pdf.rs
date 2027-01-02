//! One page with the picture on it. The pixels are packed in the same way as in a PNG, so they are taken from there as they are.

use super::{SMALL, on_white, png_of, sound_scale};
use png::ColorType;
use tiny_skia::Pixmap;

/// No program has to show a page that is longer, 200 inches.
const LONGEST_PAGE: f64 = 14_400.0;

/// One page as big as the picture, on white.
pub fn pdf(picture: &Pixmap, scale: f32) -> Option<Vec<u8>> {
    let packed = pixels_of(&png_of(
        picture,
        ColorType::Rgb,
        &on_white(picture),
        scale,
        SMALL,
    )?)?;
    let (width, height) = (picture.width(), picture.height());
    let scale = f64::from(sound_scale(scale));
    let (wide, high) = (f64::from(width) / scale, f64::from(height) / scale);
    let smaller = (LONGEST_PAGE / wide.max(high)).min(1.0);
    let (wide, high) = (number(wide * smaller), number(high * smaller));

    let mut file = File::new();
    file.part(b"<< /Type /Catalog /Pages 2 0 R >>");
    file.part(b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {wide} {high}] \
         /Resources << /XObject << /Picture 4 0 R >> >> /Contents 5 0 R >>"
    );
    file.part(page.as_bytes());
    let about = format!(
        "/Type /XObject /Subtype /Image /Width {width} /Height {height} \
         /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode \
         /DecodeParms << /Predictor 15 /Colors 3 /BitsPerComponent 8 /Columns {width} >>"
    );
    file.stream(&about, &packed);
    let draw = format!("q\n{wide} 0 0 {high} 0 0 cm\n/Picture Do\nQ");
    file.stream("", draw.as_bytes());
    Some(file.finish())
}

/// With three places behind the point, and without those that say nothing.
fn number(value: f64) -> String {
    let long = format!("{value:.3}");
    long.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// What the parts named IDAT of a PNG hold, one after the other.
fn pixels_of(png: &[u8]) -> Option<Vec<u8>> {
    let mut packed = Vec::with_capacity(png.len());
    let mut rest = png.get(8..)?;
    while let Some((long, after)) = rest.split_first_chunk::<4>() {
        let long = usize::try_from(u32::from_be_bytes(*long)).ok()?;
        let data = after.get(4..)?.get(..long)?;
        if after.starts_with(b"IDAT") {
            packed.extend_from_slice(data);
        }
        // Its name before the data, and its check behind.
        rest = after.get(4 + long + 4..)?;
    }
    (!packed.is_empty()).then_some(packed)
}

/// Writes one part after the other, and remembers where each begins.
struct File {
    bytes: Vec<u8>,
    begins: Vec<usize>,
}

impl File {
    fn new() -> File {
        File {
            // The second line tells other programs that there is more in it than letters.
            bytes: b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec(),
            begins: Vec::new(),
        }
    }

    fn part(&mut self, what: &[u8]) {
        self.begins.push(self.bytes.len());
        let number = self.begins.len();
        self.bytes
            .extend_from_slice(format!("{number} 0 obj\n").as_bytes());
        self.bytes.extend_from_slice(what);
        self.bytes.extend_from_slice(b"\nendobj\n");
    }

    fn stream(&mut self, about: &str, data: &[u8]) {
        let head = format!("<< {about} /Length {} >>\nstream\n", data.len());
        self.part(&[head.as_bytes(), data, b"\nendstream"].concat());
    }

    /// The table at the end says where the parts are.
    fn finish(mut self) -> Vec<u8> {
        let table = self.bytes.len();
        let all = self.begins.len() + 1;
        let mut end = format!("xref\n0 {all}\n0000000000 65535 f \n");
        for begin in &self.begins {
            end.push_str(&format!("{begin:010} 00000 n \n"));
        }
        end.push_str(&format!(
            "trailer\n<< /Size {all} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n"
        ));
        self.bytes.extend_from_slice(end.as_bytes());
        self.bytes
    }
}
