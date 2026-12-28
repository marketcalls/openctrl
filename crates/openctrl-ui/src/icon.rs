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
    Down,
    Up,
    Warning,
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
            Icon::Down => ("M4 6L8 10L12 6", false),
            Icon::Up => ("M4 10L8 6L12 10", false),
            Icon::Warning => ("M8 2.5L14 13H2ZM8 6.5V9.3M8 11V11.2", false),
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
