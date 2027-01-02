//! The window that somebody worked in last, while another app is in front of it: a presentation that was made meanwhile, or one that
//! came by itself. Nobody can click on it without a hand. So words that only this window can mean bring it to the front again.
//!
//! Everything else is for the app in front, also "hide my name" and "cut this", because that is what the person sees.

use super::{Part, Studio};
use crate::bar::is_still_meant;
use gpui::{App, Context};
use openctrl_core::Wish;
use std::time::SystemTime;

pub(super) struct WorkedIn {
    part: Part,
    since: SystemTime,
}

impl Studio {
    /// The person opened this window or spoke to it.
    pub(super) fn works_in(&mut self, part: Part) {
        let since = SystemTime::now();
        self.worked_in = Some(WorkedIn { part, since });
    }

    /// The window that a sentence may be for: the one in front, or else the one behind that alone can do this.
    pub(super) fn window_for(&mut self, wish: &Wish, cx: &mut Context<Self>) -> Option<Part> {
        let front = self.in_use(cx);
        if let Some(part @ (Part::Editor | Part::Cutting)) = front {
            self.works_in(part);
        }
        front.or_else(|| self.comes_back_for(wish, cx))
    }

    fn comes_back_for(&mut self, wish: &Wish, cx: &mut Context<Self>) -> Option<Part> {
        let worked_in = self.worked_in.as_ref();
        let part = worked_in.filter(|it| is_still_meant(&it.since))?.part;
        if !self.is_only_for(part, wish, cx) {
            return None;
        }
        match part {
            Part::Editor => self.editor_comes_to_front(cx),
            Part::Cutting => self.cutting_comes_to_front(cx),
            _ => return None,
        }
        Some(part)
    }

    fn is_only_for(&mut self, part: Part, wish: &Wish, cx: &mut App) -> bool {
        match part {
            Part::Editor => self.editor_alone_can(wish, cx),
            Part::Cutting => self.cutting_alone_can(wish, cx),
            _ => false,
        }
    }
}
