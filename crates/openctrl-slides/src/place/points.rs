//! Points with a dash before each.

use super::{Board, Page, is_at_most, part};
use crate::divide::{Fit, Ways, parts_of, tight};
use crate::layout::{FREE_IN_BOX, Layout, points};
use crate::place::Words;
use crate::role::Role;
use openctrl_core::editor::Area;
use openctrl_core::slides::look::STEPS_TO_FIT;
use openctrl_core::slides::{Form, Setting, Slide};
use std::ops::Range;

/// First in the middle of the slide, then over its whole width, and at the end closer together.
const WAYS: Ways = Ways {
    steps: STEPS_TO_FIT,
    at: |steps| {
        let both = |step: &i32| [Form::Usual, Form::Wide].map(|form| Setting { step: *step, form });
        let usual = steps.iter().flat_map(both);
        usual.chain(tight(steps)).collect()
    },
};

impl Board<'_> {
    pub(super) fn points(&self, slide: &Slide) -> Vec<Page> {
        let top = self.top(slide);
        let set = |range: Range<usize>, setting: Setting, room: Area| -> Words {
            let place = points(room.grown(FREE_IN_BOX), setting.form != Form::Usual);
            let texts = &slide.points[range];
            self.list(Role::Points, texts, setting, place.width)
                .within(place)
        };
        let fits = |range, setting| {
            let words = set(range, setting, top.room);
            Fit::of(is_at_most(words.height, top.room.height), words.keeps_words)
        };
        let parts = parts_of(slide, slide.points.len(), &WAYS, fits);
        let page = |(nth, (range, setting)): (usize, (Range<usize>, Setting))| {
            let (mut texts, room) = top.of_page(nth);
            texts.push(set(range.clone(), setting, room));
            let mut slide = part(slide, nth, setting);
            slide.points = slide.points[range].to_vec();
            self.page(Layout::Points, slide, texts)
        };
        parts.into_iter().enumerate().map(page).collect()
    }
}
