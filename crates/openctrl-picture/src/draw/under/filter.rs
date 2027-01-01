//! The filters: gray, old, pencil and sharp.

use super::paint::{brightness, mixed, repaint};
use crate::pixels::bands::in_bands;
use crate::pixels::blur::Plane;
use crate::pixels::sane;
use crate::pixels::size::{Beyond, bytes};
use crate::sheet::Filter;
use openctrl_core::editor::FilterKind;
use tiny_skia::Pixmap;

/// How far the lines of a pencil and the sharper edges reach, in points.
const PENCIL: f32 = 2.4;
const SHARP: f32 = 0.9;

pub(super) fn change(picture: &mut Pixmap, filter: &Filter, scale: f32) {
    let strength = sane(filter.strength, 0.0, 1.0);
    if strength == 0.0 {
        return;
    }
    let scale = sane(scale, 0.5, 8.0);
    match filter.kind {
        FilterKind::Gray => repaint(picture, None, |color| {
            mixed(color, [brightness(color); 3], strength)
        }),
        FilterKind::Old => repaint(picture, None, |color| mixed(color, old(color), strength)),
        FilterKind::Pencil => pencil(picture, PENCIL * scale, strength),
        FilterKind::Sharp => sharp(picture, SHARP * scale, strength),
    }
}

/// From a dark brown to the yellow of old paper.
fn old(color: [f32; 3]) -> [f32; 3] {
    const DARK: [f32; 3] = [0.17, 0.10, 0.06];
    const MIDDLE: [f32; 3] = [0.62, 0.47, 0.32];
    const LIGHT: [f32; 3] = [0.985, 0.935, 0.82];
    let bright = brightness(color);
    if bright < 0.5 {
        mixed(DARK, MIDDLE, bright * 2.0)
    } else {
        mixed(MIDDLE, LIGHT, bright * 2.0 - 1.0)
    }
}

fn bright_plane(picture: &Pixmap) -> Plane {
    Plane::of(picture, |[red, green, blue, alpha]| {
        let bright = 77 * u32::from(*red) + 150 * u32::from(*green) + 29 * u32::from(*blue);
        // What one sees through lies on white paper.
        ((bright >> 8) as u8).saturating_add(255 - alpha)
    })
}

/// Lines where the picture gets darker, and a light shade over what is dark.
fn pencil(picture: &mut Pixmap, reach: f32, strength: f32) {
    const LEAD: [f32; 3] = [44.0, 42.0, 50.0];
    const PAPER: [f32; 3] = [252.0, 251.0, 248.0];
    let bright = bright_plane(picture);
    let around = bright_plane(picture).blurred(reach, Beyond::IsLikeTheEdge);
    let width = picture.width() as usize;
    in_bands(picture.data_mut(), width * 4, |first, rows| {
        for (number, pixel) in rows.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let place = first * width + number;
            let around = around.at(place);
            let line = ((bright.at(place) + 3.0) / (around + 3.0)).min(1.0);
            let shade = 1.0 - 0.3 * (1.0 - around / 255.0).powi(2);
            let drawn = mixed(LEAD, PAPER, line * line * line * shade);
            let alpha = f32::from(pixel[3]);
            let was = [pixel[0], pixel[1], pixel[2]].map(f32::from);
            let [red, green, blue] = mixed(was, drawn.map(|cell| cell * alpha / 255.0), strength);
            *pixel = bytes([red, green, blue, alpha]);
        }
    });
}

/// More of the difference to what is around. Only of the brightness, or colored rims would show.
fn sharp(picture: &mut Pixmap, reach: f32, strength: f32) {
    let bright = bright_plane(picture);
    let around = bright_plane(picture).blurred(reach, Beyond::IsLikeTheEdge);
    let width = picture.width() as usize;
    in_bands(picture.data_mut(), width * 4, |first, rows| {
        for (number, pixel) in rows.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let place = first * width + number;
            let more = (bright.at(place) - around.at(place)) * 1.3 * strength;
            let [red, green, blue, alpha] = pixel.map(f32::from);
            *pixel = bytes([red + more, green + more, blue + more, alpha]);
        }
    });
}
