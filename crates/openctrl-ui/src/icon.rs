//! Icons, drawn for openctrl on a grid of 16.

use gpui::{Pixels, Rgba, Styled, Svg, px, svg};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Pointer,
    Check,
    Pause,
    Return,
    Undo,
    Copy,
    Close,
    Down,
    Up,
    Warning,
    Info,
    Settings,
    Shield,
    Lock,
    Back,
    Download,
    Key,
    Terminal,
    Again,
    Microphone,
    Play,
    Plus,
    /// What is said.
    Bubble,
    Screen,
}

pub const SIZE: Pixels = px(16.0);

impl Icon {
    pub fn draw(self, size: Pixels, color: Rgba) -> Svg {
        svg()
            .data(self.source().as_bytes())
            .size(size)
            .flex_none()
            .text_color(color)
    }

    fn source(self) -> String {
        let (path, filled) = match self {
            Icon::Pointer => ("M2 2V13.4L5.8 9.6L10.2 14L14 10.2L9.6 5.8L13.4 2Z", true),
            Icon::Pause => ("M4 3H6.5V13H4ZM9.5 3H12V13H9.5Z", true),
            Icon::Check => ("M3 8.5L6.5 12L13 4.5", false),
            Icon::Return => ("M13 3.5V8.5H3.5M6.5 5.5L3.5 8.5L6.5 11.5", false),
            Icon::Undo => ("M3 6H10A3 3 0 0 1 10 12H6M5.5 3.5L3 6L5.5 8.5", false),
            Icon::Copy => ("M6 6H13V13H6ZM3.5 10.5V3.5H10.5", false),
            Icon::Close => ("M4 4L12 12M12 4L4 12", false),
            Icon::Down => ("M4 6L8 10L12 6", false),
            Icon::Up => ("M4 10L8 6L12 10", false),
            Icon::Warning => ("M8 2.5L14 13H2ZM8 6.5V9.3M8 11V11.2", false),
            Icon::Info => (
                "M2.5 8a5.5 5.5 0 1 0 11 0a5.5 5.5 0 1 0 -11 0M8 7.4V11M8 5V5.2",
                false,
            ),
            Icon::Settings => (
                "M2.5 5H7.5M11 5H13.5M2.5 11H5M8.5 11H13.5M7.5 5a1.75 1.75 0 1 0 3.5 0a1.75 1.75 0 1 0 -3.5 0M5 11a1.75 1.75 0 1 0 3.5 0a1.75 1.75 0 1 0 -3.5 0",
                false,
            ),
            Icon::Shield => ("M8 2.2L13 4V8C13 11 10.8 13 8 14C5.2 13 3 11 3 8V4Z", false),
            Icon::Lock => (
                "M4 7.5H12V13H4ZM5.5 7.5V5.5A2.5 2.5 0 0 1 10.5 5.5V7.5",
                false,
            ),
            Icon::Again => (
                "M3.5 7A4.6 4.6 0 0 1 12.3 5.6M12.5 2.6V5.8H9.3M12.5 9A4.6 4.6 0 0 1 3.7 10.4M3.5 13.4V10.2H6.7",
                false,
            ),
            Icon::Microphone => (
                "M6 4.5A2 2 0 0 1 10 4.5V7.5A2 2 0 0 1 6 7.5ZM3.5 7.5A4.5 4.5 0 0 0 12.5 7.5M8 12V14",
                false,
            ),
            Icon::Play => ("M5 3L12.5 8L5 13Z", true),
            Icon::Plus => ("M8 3V13M3 8H13", false),
            Icon::Bubble => ("M2.5 3H13.5V11H7.7L5 13.5V11H2.5Z", false),
            Icon::Screen => ("M2.5 3H13.5V10.4H2.5ZM6 13H10.3", false),
            Icon::Back => ("M10 4L6 8L10 12", false),
            Icon::Download => ("M8 2.5V9.5M5 7L8 10L11 7M3 13H13", false),
            Icon::Key => (
                "M2.5 10.5a2.75 2.75 0 1 0 5.5 0a2.75 2.75 0 1 0 -5.5 0M7.3 8.6L13 3M10.6 5.4L12.6 7.4",
                false,
            ),
            Icon::Terminal => (
                "M2.5 3.5H13.5V12.5H2.5ZM5 6.3L6.8 8L5 9.7M8.5 9.8H11",
                false,
            ),
        };
        let paint = if filled {
            r#"fill="black""#
        } else {
            r#"fill="none" stroke="black" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round""#
        };
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="{path}" {paint}/></svg>"#
        )
    }
}

/// The lines behind the top left corner of the bar: what is already finished. More than two would only be noise.
pub fn finished_steps(count: usize, color: Rgba) -> Option<Svg> {
    let path = match count {
        0 => return None,
        1 => "M7 44V23A16 16 0 0 1 23 7H166",
        _ => "M7 44V23A16 16 0 0 1 23 7H166M1 38V23A22 22 0 0 1 23 1H154",
    };
    let source = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="180" height="46" viewBox="0 0 180 46"><path d="{path}" fill="none" stroke="black" stroke-width="2" stroke-linecap="round"/></svg>"#
    );
    let lines = svg().data(source.as_bytes()).w(px(180.0)).h(px(46.0));
    Some(lines.flex_none().text_color(color))
}
