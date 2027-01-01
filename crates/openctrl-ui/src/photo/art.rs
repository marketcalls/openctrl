//! The small pictures on the buttons for ready styles, on a grid of 40. Each layer is one path with one color, because GPUI fills a
//! drawing with a single color.

use gpui::{Div, ParentElement, Rgba, Styled, div, px, rgb, svg};
use openctrl_core::editor::{BubbleForm, Color, Form, Symbol};
use std::borrow::Cow;

/// What the grid of 40 is drawn in, in points.
const SIZE: f32 = 32.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    path: Cow<'static, str>,
    color: Rgba,
    /// How thick the line is. Nothing fills it instead.
    line: Option<f32>,
    /// Long and short, for a line with gaps.
    gaps: &'static str,
}

pub type Art = Vec<Layer>;

/// Colors that differ between light and dark, so that a mark of ink can still be seen on a dark button.
#[derive(Clone, Copy)]
pub struct Paper {
    pub ink: Rgba,
    pub gray: Rgba,
}

impl Paper {
    pub fn new(dark: bool) -> Paper {
        match dark {
            true => Paper {
                ink: rgb(0xf5f1f7),
                gray: rgb(0x7d7185),
            },
            false => Paper {
                ink: rgb(0x1f1126),
                gray: rgb(0xb8afbd),
            },
        }
    }

    /// Ink follows the button. Every other color stays what it is.
    pub fn of(&self, color: Color) -> Rgba {
        match color {
            Color::INK => self.ink,
            color => on_screen(color),
        }
    }
}

pub fn on_screen(Color(red, green, blue): Color) -> Rgba {
    rgb(u32::from_be_bytes([0, red, green, blue]))
}

pub fn line(path: impl Into<Cow<'static, str>>, color: Rgba, width: f32) -> Layer {
    Layer {
        path: path.into(),
        color,
        line: Some(width),
        gaps: "",
    }
}

pub fn fill(path: impl Into<Cow<'static, str>>, color: Rgba) -> Layer {
    Layer {
        path: path.into(),
        color,
        line: None,
        gaps: "",
    }
}

impl Layer {
    pub fn with_gaps(mut self, gaps: &'static str) -> Layer {
        self.gaps = gaps;
        self
    }

    pub fn faint(mut self, seen: f32) -> Layer {
        self.color.a *= seen;
        self
    }

    fn source(&self) -> String {
        let (path, gaps) = (&self.path, self.gaps);
        let paint = match self.line {
            None => r#"fill="black""#.to_string(),
            Some(width) => format!(
                r#"fill="none" stroke="black" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round" stroke-dasharray="{gaps}""#
            ),
        };
        let paint = paint.replace(r#" stroke-dasharray="""#, "");
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40" viewBox="0 0 40 40"><path d="{path}" {paint}/></svg>"#
        )
    }
}

pub fn draw(art: &[Layer]) -> Div {
    let layers = art.iter().map(|layer| {
        svg()
            .data(layer.source().as_bytes())
            .absolute()
            .top_0()
            .left_0()
            .size(px(SIZE))
            .text_color(layer.color)
    });
    div().relative().size(px(SIZE)).flex_none().children(layers)
}

const WHITE: u32 = 0xffffff;
const INK: u32 = 0x1f1126;

const BOX: &str = "M8 11H32V29H8Z";
const CIRCLE: &str = "M8 20a12 12 0 1 0 24 0a12 12 0 1 0 -24 0";
const ROUNDED: &str =
    "M12 11H28A4 4 0 0 1 32 15V25A4 4 0 0 1 28 29H12A4 4 0 0 1 8 25V15A4 4 0 0 1 12 11Z";
const STAR: &str =
    "M20 7L23.8 15.4L33 16.3L26 22.4L28.1 31.4L20 26.7L11.9 31.4L14 22.4L7 16.3L16.2 15.4Z";
const HEXAGON: &str = "M20 7L31.5 13.5V26.5L20 33L8.5 26.5V13.5Z";
const DIAMOND: &str = "M20 7L33 20L20 33L7 20Z";
const SQUARE: &str =
    "M8 11A3 3 0 0 1 11 8H29A3 3 0 0 1 32 11V29A3 3 0 0 1 29 32H11A3 3 0 0 1 8 29Z";
const DROP: &str =
    "M20 7A11.5 11.5 0 0 1 31 20C31 27 24 30 20 35C16 30 9 27 9 20A11.5 11.5 0 0 1 20 7Z";

/// `both` ends have a head.
pub fn arrow(color: Rgba, width: f32, gaps: &'static str, both: bool, curved: bool) -> Art {
    let (shaft, head) = match curved {
        true => ("M9 31C9 18 16 13 27 13", "M33 13L24 8V18Z"),
        false => ("M10 30L27 13", "M32 8L30 19L21 10Z"),
    };
    let mut art = vec![line(shaft, color, width).with_gaps(gaps), fill(head, color)];
    if both {
        art.push(fill("M8 32L10 21L19 30Z", color));
    }
    art
}

pub fn outline(form: Form) -> &'static str {
    match form {
        Form::Box => BOX,
        Form::Circle => CIRCLE,
        Form::RoundedBox => ROUNDED,
        Form::Triangle => "M20 8L33 31H7Z",
        Form::Star => STAR,
        Form::Hexagon => HEXAGON,
        Form::Diamond => DIAMOND,
        Form::Drop => DROP,
    }
}

/// Behind a letter and behind the number of a step.
pub fn square(color: Rgba) -> Layer {
    fill(SQUARE, color)
}

pub fn letter(color: Rgba, edge: Option<Rgba>) -> Art {
    const A: &str = "M12 30L20 10L28 30M15 23H25";
    let edge = edge.map(|edge| line(A, edge, 7.0));
    edge.into_iter().chain([line(A, color, 3.4)]).collect()
}

/// The number of a step, or a letter instead.
pub fn count(letter: bool, color: Rgba) -> Layer {
    match letter {
        true => line("M16 26L20 14L24 26M17.5 22H22.5", color, 2.2),
        false => line("M18 16L21.5 13.5V26.5", color, 2.6),
    }
}

pub fn step_ground(form: Form, color: Rgba) -> Layer {
    match form {
        Form::Box => square(color),
        form => fill(outline(form), color),
    }
}

pub fn bubble(form: BubbleForm) -> &'static str {
    match form {
        BubbleForm::Rounded => {
            "M12 8H28A5 5 0 0 1 33 13V20A5 5 0 0 1 28 25H20L12 32V25A5 5 0 0 1 7 20V13A5 5 0 0 1 12 8Z"
        }
        BubbleForm::ArrowBox => "M6 12H24V7L34 18L24 29V24H6Z",
        BubbleForm::Thought => {
            "M13 25A6 6 0 0 1 11 13.5A7 7 0 0 1 24 11A6.5 6.5 0 0 1 29 24.5ZM11 28a2 2 0 1 0 4 0a2 2 0 1 0 -4 0M8 32.5a1.3 1.3 0 1 0 2.6 0a1.3 1.3 0 1 0 -2.6 0"
        }
        BubbleForm::Cloud => "M13 27A6 6 0 0 1 11 15.5A7 7 0 0 1 24 13A6.5 6.5 0 0 1 29 26.5Z",
        BubbleForm::Callout => "M8 10H32V26H8ZM20 26V34",
        BubbleForm::Note => "M8 9H32V24H8Z",
        BubbleForm::Oval => "M6 17a14 9 0 1 0 28 0a14 9 0 1 0 -28 0M14 25L11 32L20 26",
        BubbleForm::Shout => {
            "M20 6L23 12L30 9L28 15L35 18L28 21L30 27L23 24L16 32L17 24L10 27L12 21L5 18L12 15L10 9L17 12Z"
        }
        BubbleForm::Underline => "M8 26H32",
        BubbleForm::Banner => "M5 12H35L31 19L35 26H5L9 19Z",
        BubbleForm::Box | BubbleForm::Whisper => "M7 9H33V25H21L13 32V25H7Z",
    }
}

/// The lines that stand for words in a bubble.
pub fn words_in(form: BubbleForm, color: Rgba) -> Layer {
    let path = match form {
        BubbleForm::Box => "M13 17H27",
        BubbleForm::ArrowBox => "M11 18H24",
        BubbleForm::Thought => "M14 19H25",
        BubbleForm::Shout => "M14 18.5H26",
        BubbleForm::Cloud => "M14 20.5H25",
        BubbleForm::Underline => "M10 18H24",
        BubbleForm::Banner => "M13 19H27",
        _ => "M13 16.5H27",
    };
    line(path, color, 3.0)
}

pub fn magnifier(color: Rgba) -> Art {
    vec![
        fill(CIRCLE, rgb(0xc4d3cb)),
        line("M10 24L16 17L21 22L25 18L30 24", rgb(0x2e5257), 2.0),
        line(CIRCLE, color, 3.0),
    ]
}

/// A round spot that gets darker to its middle.
pub fn blur(rings: usize, color: Rgba) -> Art {
    let seen = 0.55 / rings as f32 + 0.06;
    (0..rings)
        .map(|ring| {
            let radius = 6.0 + ring as f32 * (9.0 / rings as f32);
            fill(round(radius), color).faint(seen)
        })
        .collect()
}

pub fn round(radius: f32) -> String {
    let (left, across) = (20.0 - radius, 2.0 * radius);
    format!("M{left} 20a{radius} {radius} 0 1 0 {across} 0a{radius} {radius} 0 1 0 -{across} 0Z")
}

/// Squares of this size, two of three.
pub fn squares(size: usize, color: Rgba) -> Layer {
    let count = 24_usize.div_ceil(size);
    let all = (0..count).flat_map(|y| (0..count).map(move |x| (x, y)));
    let some = all.filter(|(x, y)| (x * 7 + y * 5) % 3 != 0);
    let path: String = some
        .map(|(x, y)| {
            let (x, y) = (8 + x * size, 8 + y * size);
            format!("M{x} {y}h{size}v{size}h-{size}Z")
        })
        .collect();
    fill(path, color).faint(0.75)
}

/// The signs to put on a picture, on buttons.
pub fn symbol(symbol: &Symbol, color: Rgba, paper: &Paper) -> Art {
    let (white, dark, ink) = (rgb(WHITE), rgb(INK), paper.ink);
    let disc = |path: &'static str| vec![fill(CIRCLE, color), line(path, white, 3.0)];
    let one = |path: &'static str| vec![fill(path, color)];
    let drawn = |path: &'static str| vec![line(path, color, 2.8)];
    match symbol {
        Symbol::Check => disc("M14 20.5L18.5 25L27 16"),
        Symbol::Cross => disc("M15 15L25 25M25 15L15 25"),
        Symbol::Question => disc("M16 16.5C16 11.5 24 11.5 24 16.5C24 20 20 19.5 20 23M20 27V27.3"),
        Symbol::Exclamation => disc("M20 13V21M20 26.5V26.8"),
        Symbol::Info => disc("M20 14V14.3M20 19V27"),
        Symbol::Plus => disc("M20 14V26M14 20H26"),
        Symbol::Minus => disc("M14 20H26"),
        Symbol::Star => one(STAR),
        Symbol::Heart => {
            one("M20 32C8 24 7 18 8 14C10 8 17 8 20 14C23 8 30 8 32 14C33 18 32 24 20 32Z")
        }
        Symbol::Warning => vec![
            fill("M20 7L34 32H6Z", color),
            line("M20 16V23M20 27.5V27.8", dark, 3.0),
        ],
        Symbol::Pointer => one("M12 8L30 19L21 21.5L17 31Z"),
        Symbol::Clock => drawn("M9 20a11 11 0 1 0 22 0a11 11 0 1 0 -22 0M20 13V20L25 23"),
        Symbol::Person => {
            one("M14 15a6 6 0 1 0 12 0a6 6 0 1 0 -12 0M8 33C8 25 14 23 20 23C26 23 32 25 32 33Z")
        }
        Symbol::Lock => vec![
            line("M14 18V14A6 6 0 0 1 26 14V18", ink, 2.8),
            fill("M10 18H30V32H10Z", color),
        ],
        Symbol::Key => drawn("M8 24a5 5 0 1 0 10 0a5 5 0 1 0 -10 0M17 21L31 9M26 13L29.5 16.5"),
        Symbol::Hand => drawn(
            "M14 21V11.5A2 2 0 0 1 18 11.5V19V9A2 2 0 0 1 22 9V19V11A2 2 0 0 1 26 11V21V15.5A2 2 0 0 1 30 15.5V24C30 30 27 33 21 33C16 33 14 30 10 24.5A2 2 0 0 1 13.5 22.5Z",
        ),
        Symbol::Pin => vec![
            fill(DROP, color),
            fill("M16.5 19a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0 -7 0", white),
        ],
        Symbol::Flag => vec![
            line("M12 8V33", ink, 2.8),
            fill("M12 9H31L26 15.5L31 22H12Z", color),
        ],
        Symbol::Lamp => vec![
            fill(
                "M20 7A9.5 9.5 0 0 1 25.5 24V27H14.5V24A9.5 9.5 0 0 1 20 7Z",
                color,
            ),
            line("M16 31H24", ink, 2.8),
        ],
        Symbol::ThumbUp => {
            one("M8 18H13V32H8ZM15 18L20 7C23 7 24 10 23 15H32L30 30C30 31 29 32 28 32H15Z")
        }
        Symbol::ThumbDown => {
            one("M8 8H13V22H8ZM15 22L20 33C23 33 24 30 23 25H32L30 10C30 9 29 8 28 8H15Z")
        }
        Symbol::Smile => vec![
            fill(CIRCLE, color),
            line(
                "M15.5 16V16.5M24.5 16V16.5M14.5 22C16 27 24 27 25.5 22",
                dark,
                2.6,
            ),
        ],
        Symbol::Fire => one(
            "M21 6C22 13 31 16 31 25C31 30.5 26 34 20 34C14 34 9 30.5 9 25C9 20 12 18 13 13C15 14 16.5 16 17 18C20 15 21 11 21 6Z",
        ),
        Symbol::Eye => drawn(
            "M6 20C10 13.5 14.5 11 20 11C25.5 11 30 13.5 34 20C30 26.5 25.5 29 20 29C14.5 29 10 26.5 6 20ZM16 20a4 4 0 1 0 8 0a4 4 0 1 0 -8 0",
        ),
        Symbol::Own(_) => vec![
            line("M8 10H32V30H8Z", paper.gray, 2.4),
            line("M10 27L17 19L22 24L26 20L31 25", paper.gray, 2.4),
        ],
    }
}

/// What a button for cutting out a strip shows: what stays on both sides of it.
pub fn halves(first: &'static str, second: &'static str, paper: &Paper) -> Art {
    [first, second]
        .map(|half| fill(half, paper.gray).faint(0.55))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A path that cannot be read would leave an empty button, and nobody would know what it does.
    #[test]
    fn every_drawing_has_a_path_that_begins_somewhere() {
        let paper = Paper::new(false);
        let red = on_screen(Color::RED);
        let forms = BubbleForm::ALL.map(bubble);
        let mut paths: Vec<String> = forms.map(String::from).into();
        paths.extend([round(2.0), round(15.0), squares(4, red).path.into()]);
        paths.extend(
            symbol(&Symbol::Hand, red, &paper)
                .into_iter()
                .map(|layer| layer.path.into()),
        );
        for path in paths {
            assert!(path.starts_with('M') && path.len() > 5, "{path}");
        }
    }

    #[test]
    fn ink_can_be_seen_on_a_dark_button_and_red_stays_red() {
        let (light, dark) = (Paper::new(false), Paper::new(true));
        assert_ne!(light.of(Color::INK), dark.of(Color::INK));
        assert_eq!(light.of(Color::RED), dark.of(Color::RED));
        assert_eq!(on_screen(Color(0x12, 0x34, 0x56)), rgb(0x123456));
    }
}
