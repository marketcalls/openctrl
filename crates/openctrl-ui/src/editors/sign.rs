//! The signs of both editors, drawn for openctrl on a grid of 16 like the icons of the bar, with a thinner line.

use gpui::{Pixels, Rgba, Styled, Svg, svg};
use openctrl_core::editor::Tool;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Tool(Tool),
    Undo,
    Redo,
    Library,
    Camera,
    Video,
    Moving,
    Window,
    Tag,
    Search,
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
    Front,
    Back,
    Forward,
    Backward,
    Group,
    Ungroup,
    Flatten,
    MirrorAcross,
    MirrorDown,
    Rotate,
    Trim,
    Resize,
    LongPage,
    Canvas,
    Combine,
    Snap,
    Grid,
    Bold,
    Italic,
    Underline,
    Less,
    More,
    Scissors,
    Frame,
    Sound,
    Voice,
    Webcam,
    FrameBack,
    FrameOn,
}

impl Sign {
    pub fn draw(self, size: Pixels, color: Rgba) -> Svg {
        let path = self.path();
        let source = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="{path}" fill="none" stroke="black" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
        );
        svg()
            .data(source.as_bytes())
            .size(size)
            .flex_none()
            .text_color(color)
    }

    fn path(self) -> &'static str {
        match self {
            Sign::Tool(tool) => of(tool),
            Sign::Undo => "M3 6H10A3 3 0 0 1 10 12H6M5.5 3.5L3 6L5.5 8.5",
            Sign::Redo => "M13 6H6A3 3 0 0 0 6 12H10M10.5 3.5L13 6L10.5 8.5",
            Sign::Library => "M2.5 2.5H7V7H2.5ZM9 2.5H13.5V7H9ZM2.5 9H7V13.5H2.5ZM9 9H13.5V13.5H9Z",
            Sign::Camera => {
                "M2.2 4.8H5L6 3H10L11 4.8H13.8V12.8H2.2ZM5.7 8.6a2.3 2.3 0 1 0 4.6 0a2.3 2.3 0 1 0 -4.6 0"
            }
            Sign::Video => "M2 4.5H10V11.5H2ZM10 7.2L14 4.9V11.1L10 8.8",
            Sign::Moving => "M8 2.5V9.5M5 7L8 10L11 7M3 13H13",
            Sign::Window => "M2 3H14V13H2ZM2 6H14M4 4.5H4.2M6 4.5H6.2",
            Sign::Tag => "M2.5 2.5H8L13.7 8.2L8.2 13.7L2.5 8ZM5.2 5.2H5.4",
            Sign::Search => "M2.6 6.9a4.3 4.3 0 1 0 8.6 0a4.3 4.3 0 1 0 -8.6 0M10.1 10.1L13.6 13.6",
            Sign::Left => "M2.5 2V14M5 4.5H13M5 9H10M5 9V11.5H10V9M5 4.5V7H13V4.5",
            Sign::Center => "M8 2V14M3.5 4.5H12.5V7H3.5ZM5 9H11V11.5H5Z",
            Sign::Right => "M13.5 2V14M3 4.5H11V7H3ZM6 9H11V11.5H6Z",
            Sign::Top => "M2 2.5H14M4.5 5V13H7V5ZM9 5V10H11.5V5Z",
            Sign::Middle => "M2 8H14M4.5 3.5V12.5H7V3.5ZM9 5V11H11.5V5Z",
            Sign::Bottom => "M2 13.5H14M4.5 3V11H7V3ZM9 6V11H11.5V6Z",
            Sign::Front => "M5.5 5.5H10.5V10.5H5.5ZM2.5 7.5V2.5H7.5M13.5 8.5V13.5H8.5",
            Sign::Back => "M2.5 2.5H7.5V7.5H2.5ZM8.5 8.5H13.5V13.5H8.5ZM10 5.5V4H9.8M6 10.2V12H6.2",
            Sign::Forward => "M3 6H10V13H3ZM6 3H13V10M8 11L8 11",
            Sign::Backward => "M6 3H13V10H6ZM10 12.9H3V6",
            Sign::Group => {
                "M4 4H9V9H4ZM7.5 9V12H12V7.5H9M2 2H3M13 2H14M2 14H3M13 14H14M2 2V3M14 2V3M2 14V13M14 14V13"
            }
            Sign::Ungroup => "M2.5 2.5H8V8H2.5ZM8.5 10.5V13.5H13.5V8.5H10.5",
            Sign::Flatten => "M8 2V7.5M5.8 5.4L8 7.6L10.2 5.4M2.5 10.5H13.5M2.5 13.5H13.5",
            Sign::MirrorAcross => "M8 2V14M6 4.5V11.5H2ZM10 4.5V11.5H14Z",
            Sign::MirrorDown => "M2 8H14M4.5 6H11.5V2ZM4.5 10H11.5V14Z",
            Sign::Rotate => "M12.8 8A4.8 4.8 0 1 1 10.6 4M10.8 1.6V4.2H8.2",
            Sign::Trim => "M2 2H14V14H2ZM5.5 5.5H10.5V10.5H5.5Z",
            Sign::Resize => "M9 2.5H13.5V7M13.5 2.5L9 7M7 13.5H2.5V9M2.5 13.5L7 9",
            Sign::LongPage => {
                "M4 1.8H12V5M4 1.8V5M4 11V14.2H12V11M2.2 8H13.8M8 5.2V10.8M6.4 6.6L8 5L9.6 6.6M6.4 9.4L8 11L9.6 9.4"
            }
            Sign::Canvas => "M4.5 4.5H11.5V11.5H4.5ZM8 1.6V2.8M8 13.2V14.4M1.6 8H2.8M13.2 8H14.4",
            Sign::Combine => "M2 4H7V12H2ZM9 4H14V12H9Z",
            Sign::Snap => {
                "M3.5 2.5V8A4.5 4.5 0 0 0 12.5 8V2.5M3.5 5.2H6M10 5.2H12.5M6 2.5V8A2 2 0 0 0 10 8V2.5M3.5 2.5H6M10 2.5H12.5"
            }
            Sign::Grid => {
                "M2.5 2.5H13.5V13.5H2.5ZM6.2 2.5V13.5M9.8 2.5V13.5M2.5 6.2H13.5M2.5 9.8H13.5"
            }
            Sign::Bold => "M5 3H8.5A2.4 2.4 0 0 1 8.5 7.8H5ZM5 7.8H9.2A2.6 2.6 0 0 1 9.2 13H5Z",
            Sign::Italic => "M7 3H11.5M4.5 13H9M9.5 3L6.5 13",
            Sign::Underline => "M4.5 2.8V7.5A3.5 3.5 0 0 0 11.5 7.5V2.8M3.5 13.5H12.5",
            Sign::Less => "M4 8H12",
            Sign::More => "M4 8H12M8 4V12",
            Sign::Scissors => {
                "M2.6 4.4a1.8 1.8 0 1 0 3.6 0a1.8 1.8 0 1 0 -3.6 0M2.6 11.6a1.8 1.8 0 1 0 3.6 0a1.8 1.8 0 1 0 -3.6 0M5.8 5.6L13.5 12M5.8 10.4L13.5 4"
            }
            Sign::Frame => "M2.5 3H13.5V13H2.5ZM2.5 10.8L6 7.5L9 10.2L10.8 8.6L13.5 11",
            Sign::Sound => {
                "M2.5 6.2V9.8H4.8L8 12.5V3.5L4.8 6.2ZM10.2 6.2A2.6 2.6 0 0 1 10.2 9.8M12 4.4A5.2 5.2 0 0 1 12 11.6"
            }
            Sign::Voice => "M6 2.3H10V9H6ZM3.8 7.5C3.8 12.7 12.2 12.7 12.2 7.5M8 11.4V13.8",
            Sign::Webcam => {
                "M3.4 6.7a4.6 4.6 0 1 0 9.2 0a4.6 4.6 0 1 0 -9.2 0M6.3 6.7a1.7 1.7 0 1 0 3.4 0a1.7 1.7 0 1 0 -3.4 0M4.5 14H11.5"
            }
            Sign::FrameBack => "M11.5 3.5L6 8L11.5 12.5M3.8 3.5V12.5",
            Sign::FrameOn => "M4.5 3.5L10 8L4.5 12.5M12.2 3.5V12.5",
        }
    }
}

fn of(tool: Tool) -> &'static str {
    match tool {
        Tool::Move => "M3.5 2.5L13 7.2L8.9 8.7L7.2 12.9Z",
        Tool::Area => {
            "M2.5 5V2.5H5M7 2.5H9M11 2.5H13.5V5M13.5 7V9M13.5 11V13.5H11M9 13.5H7M5 13.5H2.5V11M2.5 9V7"
        }
        Tool::SameColor => {
            "M2.8 13.2L9.3 6.7M8.3 2.4V3.8M12.2 7.7H13.6M11.6 4.4L12.9 3.1M5.2 3.6L6.1 4.5M11.4 10.8L12.3 11.7"
        }
        Tool::Crop => "M4.5 1.8V11.5H14.2M1.8 4.5H11.5V14.2",
        Tool::CutOut => {
            "M3 2.5V5.6H13V2.5M3 13.5V10.4H13V13.5M1.8 8H3.3M5.6 8H7.1M9.4 8H10.9M13 8H14.2"
        }
        Tool::MyStyles => {
            "M3 13.2C5.6 13.2 6.4 12 6.4 10.6A1.9 1.9 0 0 0 2.8 10.2C2.5 11.6 2.9 12.4 3 13.2ZM6.3 9.3L12.9 2.6M8 10.9L13.4 3.1"
        }
        Tool::Arrow => "M3 13L13 3M6.8 3H13V9.2",
        Tool::Line => "M3 13L13 3",
        Tool::Pen => {
            "M2.3 11.2C3.6 5 6.2 3 6.9 5.6C7.7 8.6 5.4 12.6 7.9 12.6C10.6 12.6 10.6 7.6 13.7 6.3"
        }
        Tool::Marker => "M9.4 2.6L13.2 6.4L7.6 12H4V8.4ZM2.5 14H13.5",
        Tool::Shape => "M2.5 6.8H9.2V13.5H2.5ZM6.3 4.6A3.9 3.9 0 1 1 11.4 9.7",
        Tool::Symbol => {
            "M8 2.3L9.8 6L13.8 6.5L10.9 9.3L11.6 13.3L8 11.4L4.4 13.3L5.1 9.3L2.2 6.5L6.2 6Z"
        }
        Tool::Text => "M3.2 4.6V2.9H12.8V4.6M8 2.9V13.1M6.1 13.1H9.9",
        Tool::Bubble => "M2.5 3.5H13.5V11H8L5 13.5V11H2.5Z",
        Tool::Steps => "M2.5 8a5.5 5.5 0 1 0 11 0a5.5 5.5 0 1 0 -11 0M6.9 6.2L8.5 5.1V10.9",
        Tool::Magnify => {
            "M2.6 6.9a4.3 4.3 0 1 0 8.6 0a4.3 4.3 0 1 0 -8.6 0M10.1 10.1L13.6 13.6M6.9 5.1V8.7M5.1 6.9H8.7"
        }
        Tool::Hide => {
            "M1.8 8C3.6 5.2 5.7 3.9 8 3.9C10.3 3.9 12.4 5.2 14.2 8C12.4 10.8 10.3 12.1 8 12.1C5.7 12.1 3.6 10.8 1.8 8ZM3 13.2L13 2.8"
        }
        Tool::Simplify => "M2.5 3H13.5V13H2.5ZM5 6H11M5 8H11M5 10H8.4",
        Tool::Fill => "M6.6 2.2L12.6 8.2L7.6 13.2L2 7.6L7 2.6M2.6 8H12.2M14.2 10.4V12.6",
        Tool::Eraser => "M8.9 2.9L13.6 7.6L8.7 12.5H5.5L2.5 9.5ZM5.7 6.1L10.4 10.8M8.7 12.5H13.6",
    }
}
