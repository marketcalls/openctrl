//! One big number, and beside it what it is about. Both stand on the same ground.

use super::{Board, Page, Words, is_at_most, set};
use crate::divide::{Fit, Form, Setting, Ways, divide, in_form};
use crate::layout::{self, FREE_IN_BOX, Layout, area};
use crate::role::Role;
use crate::script::LINE_OF_APP;
use openctrl_core::editor::Area;
use openctrl_core::slides::look;
use openctrl_core::slides::{Number, Slide};
use std::slice::from_ref;

/// How far the deepest letters go below the line on which they stand, as a share of the size. Of both fonts of the look.
const BELOW_GROUND: f32 = 0.215;
/// How high the font of the titles says that its own line is, as a share of the size. The look has the number in the middle of a line
/// that is less high.
const LINE_OF_ITS_FONT: f32 = 1.136;
/// Between a number that needs all of the width and the text below it.
const ABOVE_TEXT: f32 = 6.0;

/// A number that is too long for a place beside its text gets all of the width.
const WAYS: Ways = Ways {
    steps: look::STEPS_TO_FIT,
    at: |steps| [in_form(steps, Form::Usual), in_form(steps, Form::Below)].concat(),
};

/// Number and text at one setting, with their boxes counted from the top of the two. One that is empty is not there.
#[derive(Default)]
struct Pair {
    texts: Vec<Words>,
    height: f32,
    fits_the_width: bool,
}

/// The number alone.
struct Value {
    words: Words,
    /// Of its letters.
    width: f32,
    /// Where it stands in the line that the look gives it, and how much of that line is below.
    ground: f32,
    below: f32,
    /// On one line over the whole width.
    fits: bool,
}

impl Board<'_> {
    pub(super) fn number(&self, slide: &Slide, number: &Number) -> Page {
        let top = self.top(slide);
        let fits = |_, setting| {
            let pair = self.pair(number, setting, top.room.height);
            let fits = pair.fits_the_width && is_at_most(pair.height, top.room.height);
            Fit::of(fits, pair.texts.iter().all(|it| it.keeps_words))
        };
        let parts = divide(1, slide.text_size, &WAYS, fits).into_iter();
        let pair = parts
            .map(|(_, setting)| self.pair(number, setting, top.room.height))
            .next();
        let pair = pair.unwrap_or_default();
        let y = top.room.y + (top.room.height - pair.height).max(0.0) / 2.0;
        let moved = |words: Words| {
            let place = Area {
                y: words.area.y + y,
                ..words.area
            };
            words.within(place)
        };
        let pair = pair.texts.into_iter().map(moved);
        let texts = top.texts.into_iter().chain(pair).collect();
        self.page(Layout::Number, slide.clone(), texts)
    }

    /// `room` is how high the two can be.
    fn pair(&self, number: &Number, setting: Setting, room: f32) -> Pair {
        let Number { value, about } = number;
        let (step, all) = (setting.step, layout::WIDTH);
        let about = |step, width| set(self.measure, Role::About, from_ref(about), step, width);
        if value.is_empty() {
            let text = about(step, all);
            return Pair {
                height: text.height,
                fits_the_width: true,
                texts: vec![ending_at(text.height, look::EDGE, text)],
            };
        }
        let value = self.value(value, step);
        match setting.form {
            _ if number.about.is_empty() => value.alone(),
            Form::Below => {
                // A number that is long for its line says nothing about the text, which stays as large as the room allows.
                let sizes = (step..=step.max(-look::STEPS_TO_FIT)).rev();
                let fits = |text: &Words| is_at_most(value.begin_below() + text.height, room);
                let text = sizes.map(|step| about(step, all)).find(fits);
                value.above(text.unwrap_or_else(|| about(step, all)))
            }
            _ => value.beside(about(step, look::ABOUT_WIDTH)),
        }
    }

    fn value(&self, value: &String, step: i32) -> Value {
        let (role, width) = (Role::Number, layout::WIDTH);
        let words = set(self.measure, role, from_ref(value), step, width);
        let (letters, face) = (words.letters, role.face());
        let spacing = letters.size * letters.spacing * value.chars().count() as f32;
        let own = self.measure.width(value, face, letters.size) + spacing;
        let free = letters.line - letters.size * LINE_OF_ITS_FONT;
        let below = free / 2.0 + letters.size * BELOW_GROUND;
        Value {
            width: own,
            ground: letters.line - below,
            below,
            fits: self.measure.is_narrower(value, own, width),
            words,
        }
    }
}

impl Value {
    /// The box is as high as the app makes the line, which stands at its end.
    fn placed(mut self, ground: f32, width: f32) -> Words {
        let size = self.words.letters.size;
        self.words.height = size * LINE_OF_APP;
        self.words.area.width = width;
        ending_at(ground + size * BELOW_GROUND, look::EDGE, self.words)
    }

    fn alone(self) -> Pair {
        Pair {
            height: self.ground + self.below,
            fits_the_width: self.fits,
            texts: vec![self.placed_on_its_own()],
        }
    }

    fn placed_on_its_own(self) -> Words {
        let ground = self.ground;
        self.placed(ground, layout::WIDTH)
    }

    /// Some digits of the font go as deep below the ground as a "g", so a text below it begins under them.
    fn begin_below(&self) -> f32 {
        self.ground + self.words.letters.size * BELOW_GROUND + ABOVE_TEXT
    }

    fn above(self, text: Words) -> Pair {
        let height = self.begin_below() + text.height;
        Pair {
            height,
            fits_the_width: self.fits,
            texts: vec![
                self.placed_on_its_own(),
                ending_at(height, look::EDGE, text),
            ],
        }
    }

    fn beside(self, text: Words) -> Pair {
        let text_below = BELOW_GROUND * text.letters.size;
        let ground = self.ground.max(text.height - text_below);
        let (x, width) = (look::EDGE + self.width + look::BESIDE_NUMBER, self.width);
        Pair {
            height: ground + self.below,
            fits_the_width: x + look::ABOUT_WIDTH <= look::EDGE + layout::WIDTH,
            texts: vec![
                self.placed(ground, width),
                ending_at(ground + text_below, x, text),
            ],
        }
    }
}

/// In a box that ends there. The app puts the last line of these texts at the end of their box, with the deepest letters just inside.
fn ending_at(end: f32, x: f32, words: Words) -> Words {
    let height = words.height + FREE_IN_BOX;
    let place = area(x, end - height, words.area.width, height);
    words.within(place)
}
