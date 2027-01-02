//! The tools on the left, two beside each other, as the design groups them. A tool only says which settings stand first on the right,
//! and what the mouse pulls in the timeline. By voice nobody needs one.

use crate::editors::{self, Sign};
use crate::film::FilmWindow;
use crate::film::tip::tip;
use gpui::{Context, IntoElement, ParentElement, StatefulInteractiveElement, Styled};
use openctrl_core::editor;
use openctrl_core::film::{Order, Track, Use};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    Trim,
    #[default]
    CutOut,
    Frame,
    Gif,
    Sound,
    Voice,
    Camera,
    Pointer,
    Hide,
}

/// The last one covers something in the picture, as its group in the editor for pictures does.
const GROUPS: [&[Tool]; 3] = [
    &[Tool::Trim, Tool::CutOut, Tool::Frame, Tool::Gif],
    &[Tool::Sound, Tool::Voice, Tool::Camera, Tool::Pointer],
    &[Tool::Hide],
];

impl Tool {
    #[cfg(test)]
    pub fn all() -> impl Iterator<Item = Tool> {
        GROUPS.into_iter().flatten().copied()
    }

    pub fn name(self) -> &'static str {
        match self {
            Tool::Trim => "Trim",
            Tool::CutOut => "Cut out",
            Tool::Frame => "Frame",
            Tool::Gif => "Save as GIF",
            Tool::Sound => "Sound",
            Tool::Voice => "Voice",
            Tool::Camera => "Camera",
            Tool::Pointer => "Pointer",
            Tool::Hide => "Hide",
        }
    }

    fn sign(self) -> Sign {
        match self {
            Tool::Trim => Sign::Trim,
            Tool::CutOut => Sign::Scissors,
            Tool::Frame => Sign::Frame,
            Tool::Gif => Sign::Moving,
            Tool::Sound => Sign::Sound,
            Tool::Voice => Sign::Voice,
            Tool::Camera => Sign::Webcam,
            Tool::Pointer => Sign::Tool(editor::Tool::Move),
            Tool::Hide => Sign::Tool(editor::Tool::Hide),
        }
    }

    /// What somebody can say instead.
    fn words(self) -> &'static str {
        match self {
            Tool::Trim => "cut off everything before here",
            Tool::CutOut => "cut out from 0:12 to 0:18",
            Tool::Frame => "save this moment as a picture",
            Tool::Gif => "save it as a GIF",
            Tool::Sound => "no sound at all",
            Tool::Voice => "make my voice louder",
            Tool::Camera => "camera to the bottom left",
            Tool::Pointer => "without the pointer",
            Tool::Hide => "hide the top right corner",
        }
    }

    /// Whose settings show what this order changed.
    pub fn of(order: &Order) -> Option<Tool> {
        Some(match order {
            Order::TrimStart(_) | Order::TrimEnd(_) | Order::KeepOnly(_) => Tool::Trim,
            Order::CutOut(_) | Order::Choose(..) | Order::CutOwnCommands | Order::BringBack(_) => {
                Tool::CutOut
            }
            Order::Loudness(Some(Track::Voice), _) | Order::Sound(Some(Track::Voice), _) => {
                Tool::Voice
            }
            Order::Loudness(..) | Order::Sound(..) => Tool::Sound,
            Order::Camera(_)
            | Order::CameraIn(_)
            | Order::CameraTo(_)
            | Order::CameraSize(_)
            | Order::CameraForm(_) => Tool::Camera,
            Order::Pointer(_) => Tool::Pointer,
            Order::Hide(..) | Order::ShowAgain(_) => Tool::Hide,
            Order::Picture(_) => Tool::Frame,
            Order::Play
            | Order::Pause
            | Order::GoTo(_)
            | Order::Listen(_)
            | Order::Speed(_)
            | Order::LetGo
            | Order::Zoom(_)
            | Order::Undo(_)
            | Order::Redo(_)
            | Order::Original
            | Order::Use(Use::Copy | Use::Save(..) | Use::SaveAs(..) | Use::Insert | Use::Close) => {
                return None;
            }
        })
    }

    /// Only the picture has it, so it is of no use for a recording that is only sound.
    pub fn needs_a_picture(self) -> bool {
        matches!(
            self,
            Tool::Frame | Tool::Gif | Tool::Camera | Tool::Pointer | Tool::Hide
        )
    }
}

impl FilmWindow {
    pub(super) fn tools(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        let groups = GROUPS.iter().enumerate().map(|(place, tools)| {
            let is_last = place + 1 == GROUPS.len();
            let tools = tools.iter().map(|tool| self.tool_button(*tool, cx));
            let tools: Vec<_> = tools.collect();
            editors::group(is_last, &theme).children(tools)
        });
        let groups: Vec<_> = groups.collect();
        editors::column(&theme).children(groups)
    }

    fn tool_button(&self, tool: Tool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let is_chosen = tool == self.tool && self.unclear().is_none();
        let button = editors::tool(tool.name(), tool.sign(), is_chosen, &self.theme).tooltip(tip(
            tool.words(),
            "",
            &self.theme,
        ));
        match self.works(tool) {
            true => button.on_click(cx.listener(move |this, _, window, cx| {
                this.take(tool, window, cx);
            })),
            false => button.opacity(0.5),
        }
    }

    fn works(&self, tool: Tool) -> bool {
        self.unclear().is_none() && !(tool.needs_a_picture() && self.is_only_sound())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_stands_there_once_and_has_its_words() {
        let names: Vec<_> = Tool::all().map(Tool::name).collect();
        let expected = [
            "Trim",
            "Cut out",
            "Frame",
            "Save as GIF",
            "Sound",
            "Voice",
            "Camera",
            "Pointer",
            "Hide",
        ];
        assert_eq!(names, expected);
    }

    /// Whatever a tooltip or a button tells somebody to say has to be understood.
    #[test]
    fn the_words_of_every_tool_are_understood() {
        use openctrl_core::film::{Millis, Said, Seen, understand};
        let seen = Seen {
            length: Millis(48_000),
            here: Millis(20_000),
            ..Seen::default()
        };
        for tool in Tool::all() {
            let said = understand(tool.words(), &seen);
            let Said::Orders(orders) = said else {
                panic!("{}: {said:?}", tool.words());
            };
            let of = Tool::of(&orders[0]);
            assert!(of.is_none_or(|of| of == tool), "{tool:?}: {orders:?}");
        }
    }
}
