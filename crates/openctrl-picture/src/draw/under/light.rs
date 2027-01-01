//! Brightness, contrast, color and tone.

use super::paint::{brightness, mixed, repaint};
use crate::sheet::Light;
use tiny_skia::Pixmap;

pub(super) fn change(picture: &mut Pixmap, light: &Light) {
    let part = |value: f32| {
        if value.is_nan() {
            0.0
        } else {
            value.clamp(-1.0, 1.0)
        }
    };
    let (bright, contrast) = (part(light.brightness), part(light.contrast));
    let (colorful, tone) = (part(light.colorful), part(light.tone));
    if [bright, contrast, colorful, tone] == [0.0; 4] {
        return;
    }
    // Black stays black and white stays white, so that words stay easy to read.
    let power = 2_f32.powf(-1.6 * bright);
    let strong = 1.0 + colorful;
    // Only less of a color, never more: a white page would stay white if it got more red.
    let less = |most: [f32; 3]| most.map(|most| 1.0 - most * tone.abs());
    let tint = if tone > 0.0 {
        less([0.0, 0.1, 0.42])
    } else {
        less([0.3, 0.1, 0.0])
    };
    let curve: Vec<f32> = (0..=255_u8)
        .map(|cell| with_contrast((f32::from(cell) / 255.0).powf(power), contrast))
        .collect();
    repaint(picture, None, |color| {
        let color = color.map(|part| curve[(part * 255.0 + 0.5) as usize]);
        let gray = [brightness(color); 3];
        let color = mixed(gray, color, strong);
        [0, 1, 2].map(|channel| color[channel].clamp(0.0, 1.0) * tint[channel])
    });
}

/// Less of it brings everything nearer to gray. More of it pulls dark and bright apart, and still tells apart what is almost white.
fn with_contrast(value: f32, contrast: f32) -> f32 {
    if contrast <= 0.0 {
        return 0.5 + (value - 0.5) * (1.0 + contrast);
    }
    let power = 1.0 + 1.8 * contrast;
    let half = |value: f32| 0.5 * (2.0 * value).powf(power);
    if value < 0.5 {
        half(value)
    } else {
        1.0 - half(1.0 - value)
    }
}
