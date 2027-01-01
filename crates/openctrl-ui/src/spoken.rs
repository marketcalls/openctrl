//! What a screen reader says by itself as soon as it changes, without anybody looking for it. Nothing of it can be seen.

use gpui::accesskit::{Live, Node, Role};
use gpui::{
    App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels,
    SharedString, Style, Window,
};
use std::panic::Location;

/// Draw it also while there is nothing to say, because a screen reader only notices what changes.
pub fn spoken(id: &'static str, words: impl Into<SharedString>) -> Spoken {
    Spoken {
        id,
        words: words.into(),
    }
}

pub struct Spoken {
    id: &'static str,
    words: SharedString,
}

impl Element for Spoken {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.into())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let nothing = Style {
            position: gpui::Position::Absolute, // it takes no room between the others
            ..Style::default()
        };
        (window.request_layout(nothing, None, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }

    /// Of a label, both systems read the value.
    fn a11y_role(&self) -> Option<Role> {
        Some(Role::Label)
    }

    fn write_a11y_info(&self, node: &mut Node) {
        node.set_value(self.words.to_string());
        node.set_live(Live::Polite);
    }
}
