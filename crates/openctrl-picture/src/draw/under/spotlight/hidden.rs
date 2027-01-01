//! What a mark hides must not show up again beside it, only because the spotlight makes the picture below the mark bigger.

use crate::mark::{Kind, Mark};
use crate::sheet::Sheet;
use openctrl_core::editor::{Area, Color, Cover};
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Rect, Transform};

/// The picture without what is hidden in this area. Nothing if nothing is.
pub(super) fn covered(full: &Pixmap, sheet: &Sheet, area: &Area) -> Option<Pixmap> {
    let hiding = sheet
        .marks
        .iter()
        .filter_map(|mark| Some((mark, hidden_by(mark)?)));
    let hiding: Vec<_> = hiding.collect();
    let mut new = None;
    for (mark, areas) in hiding {
        let around = areas.iter().copied().reduce(|one, other| one.with(&other));
        let Some(around) = around else { continue };
        // Turned around its middle, it reaches at most this far.
        let reach = around.grown(around.width.max(around.height));
        if reach.shared_with(area).is_none() {
            continue;
        }
        let picture = new.get_or_insert_with(|| full.clone());
        let middle = around.center();
        let turned = if mark.turned.is_finite() {
            mark.turned
        } else {
            0.0
        };
        let turned = Transform::from_rotate_at(turned, middle.x, middle.y);
        for area in areas {
            let color = match mark.kind {
                Kind::Hide(_) if mark.style.cover == Cover::BlackOut => mark.style.color,
                // A bigger blur would show more than the small one, so one color has to do.
                _ => mean_color(full, &area),
            };
            cover(picture, &area, color, turned);
        }
    }
    new
}

fn hidden_by(mark: &Mark) -> Option<Vec<Area>> {
    match &mark.kind {
        Kind::Hide(areas) => Some(areas.clone()),
        Kind::Simplify { words, pictures } => Some([words.as_slice(), pictures].concat()),
        _ => None,
    }
}

fn cover(picture: &mut Pixmap, area: &Area, color: Color, turned: Transform) {
    // One pixel more, because a pixel that gets bigger takes something from its neighbors.
    let area = area.grown(1.0);
    let Some(area) = Rect::from_xywh(area.x, area.y, area.width, area.height) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color_rgba8(color.0, color.1, color.2, 255);
    picture.fill_path(
        &PathBuilder::from_rect(area),
        &paint,
        FillRule::Winding,
        turned,
        None,
    );
}

fn mean_color(full: &Pixmap, area: &Area) -> Color {
    let Some(part) = crate::pixels::crop(full, *area) else {
        return Color::INK;
    };
    let mut sum = [0_u64; 3];
    for pixel in part.pixels() {
        let cells = [pixel.red(), pixel.green(), pixel.blue()];
        sum.iter_mut()
            .zip(cells)
            .for_each(|(sum, cell)| *sum += u64::from(cell));
    }
    let [red, green, blue] = sum.map(|sum| (sum / part.pixels().len().max(1) as u64) as u8);
    Color(red, green, blue)
}
