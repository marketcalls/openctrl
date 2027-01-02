//! What a sentence means while an area is chosen.

use super::chooser::Chooser;
use super::words;
use crate::own::{self, Own};
use crate::studio::{Part, Studio};
use gpui::{Context, Entity};
use openctrl_core::film::{During, during};
use openctrl_core::preset::{self, Said};
use openctrl_core::screen::shortened;
use openctrl_core::short::ends_the_work;
use openctrl_core::taking::choose::{self, Done, Order};
use openctrl_core::{Meaning, Wish, about_deciding, understand};

/// Of what they have said, in the bar.
const LONGEST: usize = 60;

const NOT_UNDERSTOOD: [&str; 2] = [
    "I did not understand that. Say “window one”, “bigger”, “take it” or “cancel”.",
    "I did not understand that. Say “window one”, “with my voice”, “start” or “cancel”.",
];

impl Studio {
    /// Whether it was about the area.
    pub(in crate::studio) fn area_hears(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let Some(open) = &mut self.area.open else {
            return false;
        };
        let Some(chooser) = open.chooser.clone() else {
            open.early.push(wish.clone());
            return true;
        };
        chooser.update(cx, |it, _| it.is_touched());
        if texts(wish).any(ends_it) {
            self.area_leaves(cx);
            return true;
        }
        let orders = texts(wish).find_map(choose::read);
        let is_name = |order: &Order| matches!(order, Order::Named(_));
        if let Some(orders) = &orders
            && !orders.iter().any(is_name)
        {
            match chooser.update(cx, |it, cx| it.follow(orders, cx)) {
                Done::No(why) => self.says(why, cx),
                done => self.area_has_done(done, wish, cx),
            }
            return true;
        }
        // "The report window" can be the name of a preset, too, and "close the other window" is none of a window here.
        let presets = &self.preferences.read(cx).settings().presets;
        let read = |text| preset::read(text, presets).or_else(|| preset::calls_this(text));
        let said = texts(wish).find_map(read);
        if let Some(said) = said
            && self.area_hears_preset(said, wish, &chooser, cx)
        {
            return true;
        }
        let why = match orders {
            Some(orders) => match chooser.update(cx, |it, cx| it.follow(&orders, cx)) {
                Done::No(why) => why,
                done => {
                    self.area_has_done(done, wish, cx);
                    return true;
                }
            },
            None => words(NOT_UNDERSTOOD, chooser.read(cx).choice.is_video()).into(),
        };
        self.area_is_not_meant(wish, why, cx)
    }

    fn area_has_done(&mut self, done: Done, wish: &Wish, cx: &mut Context<Self>) {
        match done {
            // So they see what was heard, and can leave with the button, too.
            Done::Yes => self.offers(
                shortened(wish.words.trim(), LONGEST),
                "Stop",
                Part::Area,
                cx,
            ),
            Done::Takes => self.area_takes(cx),
            Done::Leaves => self.area_leaves(cx),
            Done::No(why) => self.says(why, cx),
        }
    }

    /// Not if it is for the list of presets in the settings, which the engine knows.
    fn area_hears_preset(
        &mut self,
        said: Said,
        wish: &Wish,
        chooser: &Entity<Chooser>,
        cx: &mut Context<Self>,
    ) -> bool {
        match said {
            Said::Take(preset) => {
                let done = chooser.update(cx, |it, cx| it.follow(&[Order::Preset(preset)], cx));
                let chooser = chooser.read(cx);
                let verbs: &[&str] = match chooser.choice.is_video() {
                    true => &["record", "start"],
                    false => &["take"],
                };
                let said = wish.in_english().to_lowercase();
                let takes_it = said.split_whitespace().any(|word| verbs.contains(&word));
                let done = match done == Done::Yes && takes_it && chooser.wanted().is_ok() {
                    true => Done::Takes,
                    false => done,
                };
                self.area_has_done(done, wish, cx);
            }
            Said::Keep(name) => {
                let way = match chooser.read(cx).choice.way_to_keep() {
                    Ok(way) => way,
                    Err(why) => {
                        self.says(why, cx);
                        return true;
                    }
                };
                let mut kept = Ok(None);
                let problem = self.preferences.clone().update(cx, |it, cx| {
                    it.change(|settings| kept = settings.presets.keep(&name, way), cx);
                    it.problem().map(str::to_owned)
                });
                match kept.err().or(problem) {
                    Some(why) => self.says(why, cx),
                    None => {
                        let name = chooser.update(cx, |it, cx| it.is_kept_as(&name, cx));
                        self.says(format!("Kept as “{name}”"), cx);
                    }
                }
            }
            Said::Forget(_) | Said::Rename(..) | Said::List => return false,
        }
        true
    }

    /// Of a sum. Nothing if only an AI can read its numbers.
    fn comes_out(&self, sum: &str) -> Option<String> {
        let all = self.engine.suggest(sum).into_iter();
        let mut same = all.filter(|it| it.text == sum.trim());
        same.next().map(|it| it.label)
    }

    /// The area has no meaning for these words. What openctrl does without an AI means the same as always, and it cannot be done
    /// below a dark window. Everything else was perhaps only heard wrong, and no AI begins to work because of that: then `why`
    /// says what they can do.
    fn area_is_not_meant(&mut self, wish: &Wish, why: String, cx: &mut Context<Self>) -> bool {
        match own::of(wish) {
            // The bar, and it lies above the dark window
            Some(Own::Move(_) | Own::Over(_) | Own::Away | Own::Sign(_)) => return false,
            Some(Own::Close | Own::Minimize) => {
                self.area_leaves(cx);
                return true;
            }
            Some(Own::Settings) => {
                self.area_leaves(cx);
                return false;
            }
            None => {}
        }
        // What comes out needs no screen, and the bar lies above the dark window.
        let sum = texts(wish).find(|text| matches!(understand(text, &[]), Meaning::Sum(_)));
        if let Some(answer) = sum.and_then(|text| self.comes_out(text)) {
            self.says(answer, cx);
            return true;
        }
        // Neither does the way to decide. The engine answers in the bar, and the area waits for the next words.
        if about_deciding(wish).is_some_and(|about| !about.is_a_guess()) {
            return false;
        }
        let is_command = texts(wish).any(|text| {
            let suggested = self.engine.suggest(text);
            understand(text, &[]) != Meaning::Unknown || suggested.iter().any(|it| it.likely)
        });
        if is_command {
            self.area_leaves(cx);
            return false;
        }
        self.says(why, cx);
        true
    }
}

/// Whatever ends a task or a recording elsewhere. Nobody may be left below a dark window because they chose another word for "stop".
fn ends_it(text: &str) -> bool {
    ends_the_work(text) || during(text) == Some(During::Stop)
}

/// As it was said, and in English.
fn texts(wish: &Wish) -> impl Iterator<Item = &str> {
    std::iter::once(wish.words.as_str()).chain(wish.english.as_deref())
}
