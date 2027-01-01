//! Numbered steps.

use super::forms;
use crate::draw::letters::Letters;
use crate::draw::part::{self, Part};
use crate::draw::trace::{Pencil, around};
use crate::mark::Style;
use openctrl_core::editor::{Count, Dashes, Point};
use tiny_skia::Transform;

/// `scale` is the size of a point in the picture.
pub fn parts(middle: Point, style: &Style, scale: f32, letters: &Letters) -> Vec<Part> {
    let size = part::size(style.size, 4.0, 2000.0);
    let area = around(middle, size * scale / 2.0);
    let Some(path) = forms::outline(style.form, area, scale) else {
        return Vec::new();
    };
    let mut parts = vec![Part::fill(
        path.clone(),
        style.inside.unwrap_or(style.color),
    )];
    let width = part::size(style.edge_width, 0.0, size / 4.0) * scale;
    if let Some(color) = style.edge.filter(|_| width > 0.0) {
        let pencil = Pencil {
            color,
            width,
            dashes: Dashes::Full,
            sharp: false,
        };
        parts.extend(pencil.closed(&path, false));
    }

    let (place, share) = forms::room(style.form, area);
    let words = Style {
        size: size * 0.58,
        color: style.number_color,
        edge: None,
        italic: false,
        underlined: false,
        ..style.clone()
    };
    let set = letters.set(&label(style.count, style.number), &words, None);
    // Seen from the ink and not from the line, or a number would hang too high in its circle.
    let Some(ink) = set.ink() else {
        return parts;
    };
    let fits = (size * share / ink.width.hypot(ink.height * 0.6)).min(1.0);
    let scale = scale * fits;
    let (x, y) = (ink.center().x * scale, ink.center().y * scale);
    let to = Transform::from_row(scale, 0.0, 0.0, scale, place.x - x, place.y - y);
    parts.extend(set.parts(&words, to, scale));
    parts
}

/// 1 2 3, A B C or a b c. After Z comes AA.
pub fn label(count: Count, number: u32) -> String {
    let first = match count {
        Count::Numbers => return number.to_string(),
        Count::Capitals => b'A',
        Count::Letters => b'a',
    };
    let mut rest = number.max(1);
    let mut letters = Vec::new();
    while rest > 0 {
        rest -= 1;
        letters.push(char::from(first + (rest % 26) as u8));
        rest /= 26;
    }
    letters.iter().rev().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_count_on_after_the_last_letter() {
        let of = |count, number| label(count, number);
        assert_eq!(of(Count::Numbers, 1), "1");
        assert_eq!(of(Count::Numbers, 120), "120");
        for (number, name) in [
            (1, "A"),
            (26, "Z"),
            (27, "AA"),
            (52, "AZ"),
            (53, "BA"),
            (703, "AAA"),
        ] {
            assert_eq!(of(Count::Capitals, number), name);
            assert_eq!(of(Count::Letters, number), name.to_lowercase());
        }
        assert_eq!(of(Count::Letters, 0), "a");
        assert!(!of(Count::Capitals, u32::MAX).is_empty());
    }
}
