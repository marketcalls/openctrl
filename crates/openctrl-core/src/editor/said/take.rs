//! Only the name of a tool takes it: "arrow", "the pen, please", "switch to text".

use super::phrase::Phrase;
use crate::editor::{Order, Tool};

/// The names on the buttons, and the same word for one and for several.
const TOOLS: &[(&str, Tool)] = &[
    ("move", Tool::Move),
    ("area", Tool::Area),
    ("same color|same colour", Tool::SameColor),
    ("crop", Tool::Crop),
    ("cut out", Tool::CutOut),
    ("my styles|styles", Tool::MyStyles),
    ("arrow|arrows", Tool::Arrow),
    ("line|lines", Tool::Line),
    ("pen", Tool::Pen),
    ("marker|highlighter", Tool::Marker),
    ("shape|shapes", Tool::Shape),
    ("symbol|symbols", Tool::Symbol),
    ("text", Tool::Text),
    ("bubble|speech bubble|bubbles", Tool::Bubble),
    ("steps|step", Tool::Steps),
    ("magnify|magnifier|magnifying glass", Tool::Magnify),
    ("hide", Tool::Hide),
    ("simplify", Tool::Simplify),
    ("fill", Tool::Fill),
    ("eraser", Tool::Eraser),
];

pub(super) fn read(mut p: Phrase) -> Option<Vec<Order>> {
    let has_verb = p.eat(
        "take|use|give me|switch to|pick|pick up|choose|select|get|grab|show me|go to|change to|open|i want",
    );
    // A single word behind "and" is more likely a part of a name.
    (has_verb || p.is_alone).then_some(())?;
    p.skip("the|my|an|a");
    let tool = p.one_of(TOOLS)?;
    p.skip("tool|button");
    p.over(vec![Order::Take(tool)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{Said, Seen, understand};

    #[test]
    fn the_name_on_every_button_takes_its_tool() {
        for tool in Tool::ALL {
            for text in [
                tool.name().to_string(),
                format!("Take the {}.", tool.name()),
            ] {
                let said = understand(&text, &Seen::default());
                assert_eq!(said, Said::Orders(vec![Order::Take(tool)]), "{text}");
            }
        }
    }
}
