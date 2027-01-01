//! A picture at the right, and a title with a text beside it. What has no room beside the picture goes onto a slide of its own.

use super::{Board, Page, is_at_most, part};
use crate::divide::{Fit, Ways, by_size, parts_of, tight};
use crate::layout::{FREE_IN_BOX, Layout};
use crate::role::Role;
use openctrl_core::editor::Area;
use openctrl_core::slides::Slide;
use openctrl_core::slides::look;
use std::ops::Range;

const WAYS: Ways = Ways {
    steps: look::STEPS_TO_FIT,
    at: |steps| [by_size(steps), tight(steps)].concat(),
};

impl Board<'_> {
    pub(super) fn picture(&self, slide: &Slide) -> Vec<Page> {
        let layout = Layout::Picture;
        let most_lines = look::MOST_TITLE_LINES_BESIDE_PICTURE;
        let top = self.title(slide, layout, most_lines, 0.0);
        // The line below the title is the first thing that the text says.
        let under = Some(&slide.under).filter(|it| !it.is_empty());
        let texts: Vec<String> = under.into_iter().chain(&slide.points).cloned().collect();
        let list = |range: Range<usize>, setting| {
            self.list(Role::Text, &texts[range], setting, layout.width())
        };
        let fits = |range, setting| {
            let words = list(range, setting);
            Fit::of(is_at_most(words.height, top.room.height), words.keeps_words)
        };
        let mut parts = parts_of(slide, texts.len(), &WAYS, fits).into_iter();
        let (mut first, mut shown, mut beside) = (slide.clone(), top.texts, 0);
        if let Some((range, setting)) = parts.next().filter(|(range, _)| !range.is_empty()) {
            let place = Area {
                x: look::EDGE,
                width: layout.width(),
                ..top.room.grown(FREE_IN_BOX)
            };
            beside = range.end - usize::from(under.is_some());
            shown.push(list(range, setting).within(place));
            first = part(slide, 0, setting);
        }
        // What goes onto slides without a picture finds its size there.
        let rest = Slide {
            under: String::new(),
            points: first.points.split_off(beside),
            notes: String::new(),
            picture: None,
            taken: None,
            ..slide.clone()
        };
        let mut pages = vec![self.page(layout, first, shown)];
        if !rest.points.is_empty() {
            pages.extend(self.points(&rest));
        }
        pages
    }
}
