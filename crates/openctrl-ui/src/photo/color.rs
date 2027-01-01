//! Any color: how light and how strong it is, and where a color belongs.

use openctrl_core::editor::{
    At, Color, Effect, EffectSetting, Order, Setting, ShadowSetting, Which,
};
use openctrl_picture::{Sheet, Style};

/// The two rows of the design, with a name for each that can be said.
pub const SWATCHES: [(&str, Color); 16] = [
    ("Brick", Color(0x8f, 0x2a, 0x22)),
    ("Red", Color::RED),
    ("Orange", Color(0xe8, 0x74, 0x2a)),
    ("Amber", Color::AMBER),
    ("Yellow", Color::YELLOW),
    ("Light green", Color(0x8f, 0xbf, 0x4d)),
    ("Green", Color::GREEN),
    ("Dark green", Color(0x1f, 0x5c, 0x5a)),
    ("Light blue", Color(0x4f, 0xb3, 0xc9)),
    ("Blue", Color::BLUE),
    ("Violet", Color(0x5b, 0x3f, 0xc4)),
    ("Pink", Color(0xb5, 0x47, 0x9f)),
    ("Brown", Color(0x7a, 0x4b, 0x2a)),
    ("Gray", Color(0x8d, 0x84, 0x94)),
    ("Ink", Color::INK),
    ("White", Color::WHITE),
];

/// What a row of colors is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Color,
    Inside,
    Edge,
    /// In the circle of a step, and in a bubble.
    Number,
    Words,
    Shadow,
    Border,
    /// What another color turns into, and that one.
    NewColor,
    OldColor,
    Background,
    Canvas,
}

impl Ink {
    /// Without a color it stays open, if it can.
    pub fn order(self, color: Option<Color>) -> Option<Order> {
        let setting = match self {
            Ink::Color => Setting::Color(color?),
            Ink::Inside => Setting::Inside(color),
            Ink::Edge => Setting::Edge(color),
            Ink::Number | Ink::Words => Setting::NumberColor(color?),
            Ink::Shadow => Setting::Shadow(ShadowSetting::Color(color?)),
            Ink::Border => return effect(Effect::Border, EffectSetting::Color(color?)),
            Ink::NewColor => return effect(Effect::ReplaceColor, EffectSetting::Color(color?)),
            Ink::OldColor => return effect(Effect::ReplaceColor, EffectSetting::From(color?)),
            Ink::Background => return effect(Effect::Background, EffectSetting::Color(color?)),
            Ink::Canvas => {
                return Some(Order::Canvas {
                    width: None,
                    height: None,
                    color: Some(color?),
                });
            }
        };
        Some(Order::Set {
            which: Which::Chosen,
            settings: vec![setting],
        })
    }

    pub fn now(self, style: &Style, sheet: &Sheet) -> Option<Color> {
        let whole = &sheet.whole;
        match self {
            Ink::Color | Ink::Words => Some(style.color),
            Ink::Inside => style.inside,
            Ink::Edge => style.edge,
            Ink::Number => Some(style.number_color),
            Ink::Shadow => style.shadow.map(|shadow| shadow.color),
            Ink::Border => whole.border.map(|border| border.color),
            Ink::NewColor => whole.replaced.map(|replaced| replaced.to),
            Ink::OldColor => whole.replaced.map(|replaced| replaced.from),
            Ink::Background => whole.background.map(|background| background.color),
            Ink::Canvas => None,
        }
    }
}

fn effect(effect: Effect, setting: EffectSetting) -> Option<Order> {
    Some(Order::Effect(effect, vec![setting]))
}

/// The chosen part, or else everything.
pub fn only_inside(only: bool) -> At {
    match only {
        true => At::Free,
        false => At::Everything,
    }
}

/// The darkest and the lightest of its three parts, from 0 to 1.
fn ends(Color(red, green, blue): Color) -> (f32, f32) {
    let part = |part: u8| f32::from(part) / 255.0;
    (
        part(red.min(green).min(blue)),
        part(red.max(green).max(blue)),
    )
}

/// From 0, which is black, to 1, which is white.
pub fn lightness(color: Color) -> f32 {
    let (least, most) = ends(color);
    f32::midpoint(least, most)
}

/// From 0, which is a gray, to 1.
pub fn strength(color: Color) -> f32 {
    let (least, most) = ends(color);
    if most > 0.0 {
        (most - least) / most
    } else {
        0.0
    }
}

/// The same color, as light and as strong as this. A gray gets stronger toward red, because it has no color of its own.
pub fn with(color: Color, lightness: f32, strength: f32) -> Color {
    let (lightness, strength) = (lightness.clamp(0.0, 1.0), strength.clamp(0.0, 1.0));
    let most = (2.0 * lightness / (2.0 - strength)).min(1.0);
    let least = (2.0 * lightness - most).clamp(0.0, most);
    let (old_least, old_most) = ends(color);
    let part = |part: u8, otherwise: f32| {
        let place = match old_most - old_least {
            range if range > 0.0 => (f32::from(part) / 255.0 - old_least) / range,
            _ => otherwise,
        };
        ((least + place * (most - least)) * 255.0).round() as u8
    };
    Color(part(color.0, 1.0), part(color.1, 0.0), part(color.2, 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_sliders_show_what_the_design_shows() {
        let brick = SWATCHES[0].1;
        assert_eq!((lightness(brick) * 100.0).round(), 35.0);
        assert_eq!((strength(brick) * 100.0).round(), 76.0);
    }

    #[test]
    fn a_color_that_is_not_changed_stays_what_it_is() {
        for (name, color) in SWATCHES {
            let same = with(color, lightness(color), strength(color));
            let near = |one: u8, other: u8| one.abs_diff(other) <= 1;
            assert!(
                near(same.0, color.0) && near(same.1, color.1) && near(same.2, color.2),
                "{name}: {same:?}"
            );
        }
    }

    #[test]
    fn lighter_and_stronger_have_ends() {
        let red = Color::RED;
        assert_eq!(with(red, 1.0, 0.5), Color::WHITE);
        assert_eq!(with(red, 0.0, 0.5), Color(0, 0, 0));
        assert_eq!(with(red, 7.0, -2.0), Color::WHITE);
        let Color(one, two, three) = with(red, 0.5, 0.0);
        assert!(one == two && two == three, "a gray");
        let gray = Color(128, 128, 128);
        let Color(red, green, blue) = with(gray, 0.5, 0.8);
        assert!(red > green && green == blue);
    }

    #[test]
    fn what_cannot_be_open_gives_no_order() {
        assert_eq!(Ink::Color.order(None), None);
        assert_eq!(Ink::Background.order(None), None);
        assert!(Ink::Inside.order(None).is_some() && Ink::Edge.order(None).is_some());
    }
}
