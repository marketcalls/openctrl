//! Own styles as a text for a file. Each style begins with its name and ends with "complete", so a text that was cut off is noticed. What
//! a style does not mention is as usual for its tool, so a newer openctrl can add something and still read the old file:
//!
//! ```text
//! openctrl styles 1
//! style Red and wide
//! set Work colors
//! tool Arrow
//! color e0362c
//! width 8
//! complete
//! ```

use super::{FIRST_SET, OwnStyle, has_a_look};
use crate::editor::look;
use crate::editor::words::plain;
use crate::mark::{Shadow, Style};
use openctrl_core::editor::{
    Align, Behind, BubbleForm, Color, Count, Cover, Dashes, Direction, Form, Symbol, Tip, Tool,
};
use std::fmt::Write;

const FIRST: &str = "openctrl styles 1";
/// No field may be called like that, or begin like that.
const LAST: &str = "complete";
/// More than that is no file of openctrl.
const LONGEST: usize = 4 << 20;

/// A value in one line, and back. Nothing if the line says something else.
trait Value: Sized {
    fn write(&self) -> String;
    fn read(text: &str) -> Option<Self>;
}

/// The names of the variants are the words in the file.
macro_rules! named {
    ($($kind:ident: $($name:ident)+;)+) => {$(
        impl Value for $kind {
            fn write(&self) -> String {
                match self {
                    $($kind::$name => stringify!($name).into(),)+
                }
            }

            fn read(text: &str) -> Option<$kind> {
                match text {
                    $(stringify!($name) => Some($kind::$name),)+
                    _ => None,
                }
            }
        }
    )+};
}

named! {
    Align: Left Center Right;
    Behind: Empty FilledIn;
    BubbleForm: Rounded Box Oval Thought Cloud Shout Whisper Callout Underline Banner ArrowBox Note;
    Count: Numbers Capitals Letters;
    Cover: BlackOut Blur Squares;
    Dashes: Full Dashes Dots;
    Direction: TopLeft Top TopRight Left Around Right BottomLeft Bottom BottomRight;
    Form: Box Circle RoundedBox Triangle Star Hexagon Diamond Drop;
    Tip: Plain Flat Head Dot;
    Tool: Move Area SameColor Crop CutOut MyStyles Arrow Line Pen Marker Shape Symbol Text Bubble Steps Magnify Hide Simplify
        Fill Eraser;
}

/// Those without a file of the person.
macro_rules! symbols {
    ($($name:ident)+) => {
        impl Value for Symbol {
            fn write(&self) -> String {
                match self {
                    $(Symbol::$name => stringify!($name).into(),)+
                    Symbol::Own(name) => format!("own {}", Value::write(name)),
                }
            }

            fn read(text: &str) -> Option<Symbol> {
                match text {
                    $(stringify!($name) => Some(Symbol::$name),)+
                    other => Some(Symbol::Own(Value::read(other.strip_prefix("own ")?)?)),
                }
            }
        }
    };
}

symbols! {
    Check Cross Question Exclamation Star Heart Plus Minus Pointer Hand Pin Flag Lamp Lock Warning Info ThumbUp ThumbDown Smile
    Fire Clock Eye Person Key
}

impl Value for bool {
    fn write(&self) -> String {
        if *self { "yes" } else { "no" }.into()
    }

    fn read(text: &str) -> Option<bool> {
        match text {
            "yes" => Some(true),
            "no" => Some(false),
            _ => None,
        }
    }
}

impl Value for f32 {
    fn write(&self) -> String {
        self.to_string()
    }

    fn read(text: &str) -> Option<f32> {
        text.parse().ok().filter(|number: &f32| number.is_finite())
    }
}

impl Value for Color {
    fn write(&self) -> String {
        format!("{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    fn read(text: &str) -> Option<Color> {
        if text.len() != 6 || !text.bytes().all(|it| it.is_ascii_hexdigit()) {
            return None;
        }
        let part = |at: usize| u8::from_str_radix(text.get(at..at + 2)?, 16).ok();
        Some(Color(part(0)?, part(2)?, part(4)?))
    }
}

/// A line break in it would begin a new line of the file.
impl Value for String {
    fn write(&self) -> String {
        let text = self.replace('\\', "\\\\");
        text.replace('\n', "\\n").replace('\r', "\\r")
    }

    fn read(text: &str) -> Option<String> {
        let mut read = String::new();
        let mut signs = text.chars();
        while let Some(sign) = signs.next() {
            read.push(match sign {
                '\\' => match signs.next()? {
                    'n' => '\n',
                    'r' => '\r',
                    '\\' => '\\',
                    _ => return None,
                },
                sign => sign,
            });
        }
        Some(read)
    }
}

/// "none" for nothing. Nothing else that can be missing is written like that.
impl<T: Value> Value for Option<T> {
    fn write(&self) -> String {
        self.as_ref().map_or_else(|| "none".into(), |it| it.write())
    }

    fn read(text: &str) -> Option<Option<T>> {
        match text {
            "none" => Some(None),
            text => T::read(text).map(Some),
        }
    }
}

impl Value for Shadow {
    fn write(&self) -> String {
        let (direction, color) = (self.direction.write(), self.color.write());
        format!("{direction} {color} {} {}", self.soft, self.distance)
    }

    fn read(text: &str) -> Option<Shadow> {
        let mut parts = text.split(' ');
        let shadow = Shadow {
            direction: Value::read(parts.next()?)?,
            color: Value::read(parts.next()?)?,
            soft: Value::read(parts.next()?)?,
            distance: Value::read(parts.next()?)?,
        };
        parts.next().is_none().then_some(shadow)
    }
}

/// Writes and reads the same fields, so that none can be forgotten on one side.
macro_rules! fields {
    ($($name:ident)+) => {
        fn write_style(text: &mut String, style: &Style) {
            $(let _ = writeln!(text, "{} {}", stringify!($name), style.$name.write());)+
        }

        /// False if there is no such field, or if the value is none.
        fn read_field(style: &mut Style, name: &str, value: &str) -> bool {
            match name {
                $(stringify!($name) => Value::read(value).map(|it| style.$name = it).is_some(),)+
                _ => false,
            }
        }
    };
}

fields! {
    color inside edge edge_width width line start end start_size end_size see_through curved smooth square_tip follows_text shadow
    form bubble grows symbol font bold italic underlined align size line_space count number_color bigger cover strength alike
    everywhere behind soft_edge colors_from_picture pictures_too
}

pub fn write(styles: &[OwnStyle]) -> String {
    let mut text = format!("{FIRST}\n");
    for own in styles {
        // Writing into a text cannot fail.
        let _ = writeln!(text, "style {}", own.name.write());
        let _ = writeln!(text, "set {}", own.set.write());
        let _ = writeln!(text, "tool {}", own.tool.write());
        write_style(&mut text, &own.style);
        let _ = writeln!(text, "{LAST}");
    }
    text
}

/// All of them, or what is wrong. Nobody gets half a style.
pub fn read(text: &str) -> Result<Vec<OwnStyle>, String> {
    if text.len() > LONGEST {
        return Err("This file is too large for a list of styles.".into());
    }
    let mut lines = text.lines().map(str::trim_end).enumerate();
    if lines.next().is_none_or(|(_, first)| first != FIRST) {
        return Err("This is no list of styles, or one of a newer openctrl.".into());
    }
    let mut lines = lines.filter(|(_, line)| !line.is_empty());
    let mut styles: Vec<OwnStyle> = Vec::new();
    while let Some((at, line)) = lines.next() {
        let wrong = || format!("Line {} of the styles cannot be read.", at + 1);
        let name = line.strip_prefix("style ").and_then(String::read);
        let name = name
            .filter(|name| !plain(name).is_empty())
            .ok_or_else(wrong)?;
        let own = read_one(name, &mut lines)?;
        if styles
            .iter()
            .any(|other| plain(&other.name) == plain(&own.name))
        {
            return Err(format!("The style {} is there twice.", own.name));
        }
        styles.push(own);
    }
    Ok(styles)
}

fn read_one<'a>(
    name: String,
    lines: &mut impl Iterator<Item = (usize, &'a str)>,
) -> Result<OwnStyle, String> {
    let cut_off = || format!("The style {name} is not complete.");
    let (mut at, mut line) = lines.next().ok_or_else(cut_off)?;
    let mut set = FIRST_SET.to_string();
    if let Some(name) = line.strip_prefix("set ") {
        set = String::read(name)
            .filter(|set| !plain(set).is_empty())
            .ok_or_else(|| format!("Line {} of the styles names no set.", at + 1))?;
        (at, line) = lines.next().ok_or_else(cut_off)?;
    }
    let tool: Option<Tool> = line.strip_prefix("tool ").and_then(Value::read);
    let tool = tool.filter(|tool| has_a_look(*tool));
    let tool = tool.ok_or_else(|| format!("Line {} of the styles names no tool.", at + 1))?;
    let mut style = Style::of(tool);
    let mut seen = Vec::new();
    loop {
        let (at, line) = lines.next().ok_or_else(cut_off)?;
        if line == LAST {
            break;
        }
        let wrong = || format!("Line {} of the styles cannot be read.", at + 1);
        let (field, value) = line.split_once(' ').ok_or_else(wrong)?;
        if seen.contains(&field) || !read_field(&mut style, field, value) {
            return Err(wrong());
        }
        seen.push(field);
    }
    look::limited(&mut style, tool);
    Ok(OwnStyle {
        name,
        set,
        tool,
        style,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some() -> Vec<OwnStyle> {
        let arrow = Style {
            width: 8.25,
            inside: Some(Color(1, 2, 255)),
            shadow: Some(Shadow::default()),
            font: Some("A \\ font\nwith two lines".into()),
            symbol: Symbol::Own("my sign.png".into()),
            ..Style::of(Tool::Arrow)
        };
        let own = |name: &str, set: &str, tool, style| OwnStyle {
            name: name.into(),
            set: set.into(),
            tool,
            style,
        };
        vec![
            own("Red and wide", "Work colors", Tool::Arrow, arrow),
            own("लाल", FIRST_SET, Tool::Bubble, Style::of(Tool::Bubble)),
        ]
    }

    #[test]
    fn what_was_written_is_read_again() {
        assert_eq!(read(&write(&some())).unwrap(), some());
        assert_eq!(read(&write(&[])).unwrap(), []);
        let with_a_look = Tool::ALL.into_iter().filter(|tool| has_a_look(*tool));
        for tool in with_a_look {
            let one = vec![OwnStyle {
                name: "one".into(),
                set: FIRST_SET.into(),
                tool,
                style: Style::of(tool),
            }];
            assert_eq!(read(&write(&one)).unwrap(), one);
        }
    }

    #[test]
    fn line_ends_of_windows_are_read() {
        let text = write(&some()).replace('\n', "\r\n");
        assert_eq!(read(&text).unwrap(), some());
    }

    #[test]
    fn a_text_that_was_cut_off_anywhere_is_an_error_or_whole_styles() {
        let whole = write(&some());
        for end in 0..whole.len() {
            let Some(text) = whole.get(..end) else {
                continue;
            };
            if let Ok(styles) = read(text) {
                assert!(styles.len() < 2 || end == whole.len() - 1, "{end}");
                let all = some();
                for (one, other) in styles.iter().zip(&all) {
                    assert_eq!(one, other, "{end}");
                }
            }
        }
    }

    #[test]
    fn what_is_broken_is_named() {
        let text = write(&some());
        for (from, to) in [
            ("width 8.25", "width wide"),
            ("width 8.25", "width NaN"),
            ("width 8.25", "width 8.25\nwidth 9"),
            ("color e0362c", "color red"),
            ("color e0362c", "colour e0362c"),
            ("tool Arrow", "tool Move"),
            ("tool Arrow", "tool Hammer"),
            ("set Work colors", "set"),
            ("set Work colors", "set ..."),
            ("set Work colors", "set Work\nset colors"),
            ("style Red and wide", "style ..."),
            ("लाल", "red and WIDE"),
        ] {
            let broken = text.replacen(from, to, 1);
            assert_ne!(broken, text, "{from}");
            assert!(read(&broken).is_err(), "{from} -> {to}");
        }
        assert!(read("").is_err());
        assert!(read("something else").is_err());
    }

    #[test]
    fn what_is_not_mentioned_is_as_usual() {
        let text = write(&some()).replacen("width 8.25\n", "", 1);
        let text = text.replacen("set Work colors\n", "", 1);
        let first = &read(&text).unwrap()[0];
        assert_eq!(first.style.width, Style::of(Tool::Arrow).width);
        assert_eq!(first.set, FIRST_SET);
    }

    #[test]
    fn a_number_outside_of_its_limits_comes_back_into_them() {
        let text = write(&some()).replace("width 8.25", "width 8000000");
        let style = &read(&text).unwrap()[0].style;
        assert!(style.width <= 100.0);
    }
}
