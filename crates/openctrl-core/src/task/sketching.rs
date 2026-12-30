//! What the AI draws over the screen for the person.

use super::Outcome;
use super::picture::Part;
use super::plain::plain;
use super::run::{BREAK, CONTINUE, Run};
use crate::action::Action;
use crate::drawing::Spot;
use crate::pixels::differ;
use crate::scene::Scene;
use crate::screen::{Control, Place};
use crate::sketch::{Aim, Drawn, Mark, OnScreen, Sketch};
use std::ops::ControlFlow;

const GONE: &str = "One of these controls is not there any more or not in view, so nothing was drawn. Look at the new list.";
const LOOKS_DIFFERENT: &str = "The window looks different there since the picture was taken, so nothing was drawn. Look at the new \
    picture. What moves by itself, such as a film, cannot be marked: use a board beside it.";
const IS_DRAWN: &str =
    "The person sees what you drew. It stays while they read, so do not draw it again.";

/// Why there is no sketch.
enum No {
    /// For the AI.
    Told(&'static str),
    /// The task is over.
    Over(Outcome),
}

impl From<&'static str> for No {
    fn from(why: &'static str) -> No {
        No::Told(why)
    }
}

impl From<Outcome> for No {
    fn from(outcome: Outcome) -> No {
        No::Over(outcome)
    }
}

/// Around what a mark is about, in points. An arrow has only a point there.
const AROUND: f32 = 12.0;

/// What of the last sketch still stands there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Stands {
    #[default]
    Nothing,
    Marks,
    Board,
}

impl Run<'_, '_> {
    pub(super) fn draw(&mut self, sketch: Sketch<Aim>) -> Result<ControlFlow<()>, Outcome> {
        self.memory.record.spoil(); // only an AI knows what to draw today
        let Sketch { marks, mut board } = sketch;
        let mut marks = match self.where_they_are(marks) {
            Ok(marks) => marks,
            Err(No::Over(outcome)) => return Err(outcome),
            Err(No::Told(why)) => {
                self.note(why.into());
                // What comes after it counts on it.
                return Ok(BREAK);
            }
        };
        let masker = &self.memory.masker;
        let in_board = board.iter_mut().flat_map(|board| {
            let marks = board.marks.iter_mut().map(|mark| &mut mark.words);
            marks.chain([&mut board.title, &mut board.text])
        });
        for words in marks.iter_mut().map(|mark| &mut mark.words).chain(in_board) {
            *words = masker.for_the_person(&plain(words));
        }
        // Whoever draws again and again gets nowhere.
        self.memory.learned |= self.stands == Stands::Nothing;
        self.stands = match marks.is_empty() {
            true => Stands::Board,
            false => Stands::Marks,
        };
        let look = &self.shown.look;
        let drawn = Drawn {
            sketch: Sketch { marks, board },
            window: look.window.as_ref().map(|window| window.place),
            things: look.controls.iter().map(|control| control.place).collect(),
        };
        self.on_the_screen(OnScreen::Draw(Box::new(drawn)));
        self.note(IS_DRAWN.into());
        Ok(CONTINUE)
    }

    /// The next step of openctrl can put something else under the marks.
    pub(super) fn marks_leave_before(&mut self, action: &Action) {
        let changes_nothing = matches!(action, Action::ReadText(_) | Action::WaitFor(..));
        if !changes_nothing {
            self.marks_leave();
        }
    }

    pub(super) fn marks_leave(&mut self) {
        if self.stands == Stands::Marks {
            self.stands = Stands::Board;
            self.on_the_screen(OnScreen::WithoutMarks);
        }
    }

    /// The person pressed Stop, and that means everything.
    pub(super) fn sketch_leaves(&mut self) {
        if std::mem::take(&mut self.stands) != Stands::Nothing {
            self.on_the_screen(OnScreen::Nothing);
        }
    }

    fn on_the_screen(&mut self, what: OnScreen) {
        self.worker.person.show(Scene::Sketch(what));
    }

    /// The same marks with places on the screen, as it is now.
    fn where_they_are(&mut self, marks: Vec<Mark<Aim>>) -> Result<Vec<Mark<Place>>, No> {
        let mut in_picture: Vec<Place> = Vec::new();
        for mark in &marks {
            if let Some(Aim::Picture(place)) = mark.shape.at() {
                in_picture.push(*place);
            }
            in_picture.extend(mark.shape.spots().into_iter().map(point));
        }
        let part = match in_picture.is_empty() {
            true => None,
            false => {
                self.memory.look_closer = true; // with the next request, or it could not repair this
                Some(self.same_picture(&in_picture)?)
            }
        };
        let there = |(x, y): Spot| part.map_or((x, y), |part| part.there((x, y)));
        let mut placed = Vec::new();
        for mark in marks {
            let to = match mark.shape.at() {
                Some(Aim::Control(control)) => {
                    self.place_now(*control).filter(|it| self.is_in_view(it))
                }
                Some(Aim::Picture(place)) => {
                    let (x, y) = there((place.x, place.y));
                    let (right, bottom) = there((place.x + place.width, place.y + place.height));
                    Some(Place {
                        x,
                        y,
                        width: right - x,
                        height: bottom - y,
                    })
                }
                None => None,
            };
            placed.push(mark.moved(|_| to, there).ok_or(GONE)?);
        }
        Ok(placed)
    }

    /// What the picture shows that the AI saw, if it still looks like that at these places in it.
    fn same_picture(&mut self, places: &[Place]) -> Result<Part, No> {
        let ends = places
            .iter()
            .flat_map(|it| [(it.x, it.y), (it.x + it.width, it.y + it.height)]);
        let ends: Vec<_> = ends.collect();
        self.part_of_picture(&ends)?;
        // It took the AI a while to say this.
        let now = self.look(true)?;
        self.memory.is_shown(now);
        let part = self.part_of_picture(&ends)?;
        let around = |it: &Place| {
            let ((x, y), (right, bottom)) = (
                part.there((it.x, it.y)),
                part.there((it.x + it.width, it.y + it.height)),
            );
            Place {
                x: x - AROUND,
                y: y - AROUND,
                width: right - x + 2.0 * AROUND,
                height: bottom - y + 2.0 * AROUND,
            }
        };
        let around: Vec<_> = places.iter().map(around).collect();
        let (shown, now) = (&self.shown.look.picture, &self.memory.newest.look.picture);
        match (shown, now) {
            (Some(shown), Some(now)) if !differ(shown, now, &around) => Ok(part),
            _ => Err(LOOKS_DIFFERENT.into()),
        }
    }

    fn is_in_view(&self, place: &Place) -> bool {
        let window = self.memory.newest.look.window.as_ref();
        // Some windows do not tell where they are.
        let window = window.map(|it| it.place).filter(|it| it.width > 0.0);
        let (x, y) = (place.x + place.width / 2.0, place.y + place.height / 2.0);
        window.is_none_or(|window| window.has(x, y)) || self.is_in_menu(place)
    }

    /// An open menu can hang out of its window.
    fn is_in_menu(&self, place: &Place) -> bool {
        let is_it = |control: &Control| control.in_menu && control.place == *place;
        self.shown.look.controls.iter().any(is_it)
    }
}

fn point((x, y): Spot) -> Place {
    Place {
        x,
        y,
        ..Place::default()
    }
}
