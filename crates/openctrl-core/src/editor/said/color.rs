//! Colors by their names, and as people write them for a web page.

use super::phrase::Phrase;
use crate::editor::Color;

/// The first ones are those of the design. What is no color of its own there has the name that most people would give it.
const NAMES: &[(&str, Color)] = &[
    ("red", Color::RED),
    ("amber", Color::AMBER),
    ("green", Color::GREEN),
    ("blue", Color::BLUE),
    ("ink", Color::INK),
    ("white", Color::WHITE),
    ("black", Color(0, 0, 0)),
    ("gray|grey", Color(0x80, 0x80, 0x80)),
    ("yellow", Color(0xfa, 0xd2, 0x1e)),
    ("orange", Color(0xf2, 0x7a, 0x1a)),
    ("pink", Color(0xee, 0x5a, 0xa0)),
    ("purple", Color(0x7d, 0x3c, 0xb5)),
    ("violet", Color(0x8f, 0x5f, 0xd6)),
    ("brown", Color(0x85, 0x55, 0x2e)),
    ("turquoise", Color(0x22, 0xb5, 0xad)),
    ("teal", Color(0x12, 0x80, 0x80)),
    ("cyan", Color(0x1f, 0xbf, 0xe0)),
    ("magenta", Color(0xd1, 0x2b, 0xc0)),
    ("navy|navy blue", Color(0x17, 0x2a, 0x5c)),
    ("sky blue", Color(0x7d, 0xbd, 0xf0)),
    ("beige", Color(0xe8, 0xdc, 0xc0)),
    ("gold|golden", Color(0xcf, 0xa0, 0x2c)),
    ("silver", Color(0xbf, 0xc3, 0xc8)),
    ("olive", Color(0x75, 0x7a, 0x26)),
    ("maroon", Color(0x78, 0x1e, 0x2c)),
    ("lime|lime green", Color(0x8c, 0xd0, 0x2f)),
];

/// How much of white or of black is in a light and in a dark color.
const LIGHT: f32 = 0.5;
const DARK: f32 = 0.35;

#[derive(Clone, Copy)]
enum Shade {
    Light,
    Dark,
    Plain,
}

/// "Red", "light blue", "the color green". Not "the color of the sky", which somebody has to look at.
pub(super) fn color(p: &mut Phrase) -> Option<Color> {
    p.read(|p| {
        p.skip("the color|the colour|color|colour");
        if let Some(found) = written(p) {
            return Some(found);
        }
        let shades = [
            ("light|pale|soft", Shade::Light),
            ("dark|deep", Shade::Dark),
            ("bright|strong|plain", Shade::Plain),
        ];
        let shade = p.one_of(&shades).unwrap_or(Shade::Plain);
        let found = p.one_of(NAMES)?;
        p.skip("color|colour|colored|coloured");
        Some(match shade {
            Shade::Light => mixed(found, 255.0, LIGHT),
            Shade::Dark => mixed(found, 0.0, DARK),
            Shade::Plain => found,
        })
    })
}

/// "Button red": two things were said, and the first color belongs to the first of them.
pub(super) fn ends_with_a_color(name: &str) -> bool {
    let last = name.to_lowercase();
    let last = last.rsplit(' ').next().unwrap_or_default();
    let mut names = NAMES.iter().flat_map(|(names, _)| names.split('|'));
    names.any(|known| known == last)
}

/// "#E0362C".
fn written(p: &mut Phrase) -> Option<Color> {
    let digits = p.plain().strip_prefix('#').filter(|it| it.len() == 6)?;
    let all = u32::from_str_radix(digits, 16).ok()?;
    let [_, red, green, blue] = all.to_be_bytes();
    p.at += 1;
    Some(Color(red, green, blue))
}

fn mixed(color: Color, with: f32, part: f32) -> Color {
    let mix = |it: u8| (f32::from(it) * (1.0 - part) + with * part).round() as u8;
    Color(mix(color.0), mix(color.1), mix(color.2))
}

/// What the name of a color stands for. Only for tests, so that they can say "gray" like a person.
#[cfg(test)]
pub(super) fn named(name: &str) -> Color {
    let seen = crate::editor::Seen::default();
    let sentence = super::phrase::Sentence::new(name, &seen);
    color(&mut sentence.all(sentence.now())).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_a_color() {
        for (name, color) in [
            ("red", Color::RED),
            ("the color green", Color::GREEN),
            ("blue colour", Color::BLUE),
            ("#102030", Color(0x10, 0x20, 0x30)),
            ("bright red", Color::RED),
        ] {
            assert_eq!(named(name), color, "{name}");
        }
        assert_eq!(named("gray"), named("grey"));
    }

    #[test]
    fn light_and_dark_are_different_from_the_color_itself() {
        let bright = |it: Color| u32::from(it.0) + u32::from(it.1) + u32::from(it.2);
        for name in ["red", "blue", "green", "gray", "brown"] {
            let [light, plain, dark] =
                [format!("light {name}"), name.into(), format!("dark {name}")]
                    .map(|name: String| bright(named(&name)));
            assert!(light > plain && plain > dark, "{name}");
        }
    }
}
