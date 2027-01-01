//! Orders that were said. If a place or a mark is not clear, numbers stand on all that fit, and the rest waits for the answer.

use crate::photo::PhotoWindow;
use crate::photo::list::area_of;
use gpui::{Context, Window};
use openctrl_core::Wish;
use openctrl_core::editor::{Area, At, Form, Order, Use};
use openctrl_picture::{Done, Kind, Mark, Pixmap, Sheet, Thing, ThingKind};
use std::collections::VecDeque;
use std::sync::Arc;

/// More numbers than that cover the picture.
const MOST_NUMBERS: usize = 60;

const NOTHING_ASKED: &str = "There are no numbers to choose from at the moment.";
const NO_NAMES: &str =
    "I see nothing with a name in this picture. Say a place, such as “in the top left corner”.";

const COVERS_LESS: &str = "The AI has changed what hides something, so the picture goes nowhere yet. Look at it first, and then say it once more.";

/// Who gives the orders, whoever wants them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Author {
    Person,
    Ai,
}

/// What the numbers stand on, in pixels of the sheet. The first has the 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub places: Vec<Area>,
    by: By,
}

/// Who wants to know a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    /// It fits more than once, and the editor goes on with the answer.
    Editor,
    /// Everything with a name has one, because the person could not say it.
    Person,
}

/// What was said after an order that had to ask, or that waits for something else. Whoever goes on with something different has
/// forgotten it, above all if it was about sending.
#[derive(Clone, Default)]
pub struct Later {
    orders: VecDeque<Order>,
    sends: Option<Wish>,
    /// What covered something before an AI gave these orders. It reads the words in the picture, which may want to trick it, and
    /// nobody has seen what it did. So the picture goes nowhere before the person has, if something of this is gone.
    covers: Vec<Arc<Mark>>,
}

impl Later {
    pub fn clear(&mut self) {
        *self = Later::default();
    }
}

/// Nothing in the picture is called so. Whoever shows or says the place now gets what they have ordered.
#[derive(Clone)]
pub struct Missing {
    name: String,
    /// The one with the name, and what was said after it.
    later: Later,
}

impl PhotoWindow {
    /// One after the other, until one has to ask or cannot be done. What comes back is what came of each, and the app says what
    /// the person should hear of that: nothing here speaks. Those that change the picture are one step for undo as long as they
    /// follow each other. What was ordered by voice ends a word that is being typed, and a question that was not answered is over.
    pub fn hear(
        &mut self,
        orders: Vec<Order>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Done> {
        self.begin(
            Later {
                orders: orders.into(),
                ..Later::default()
            },
            window,
            cx,
        )
    }

    /// The same, and then the app gets the finished picture for the person in these words. But only if all of it worked, because
    /// something may still have to be hidden.
    pub fn hear_and_send(
        &mut self,
        orders: Vec<Order>,
        sends: Option<Wish>,
        author: Author,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Done> {
        let covers = match author {
            Author::Person => Vec::new(),
            Author::Ai => covers(self.work.sheet()).cloned().collect(),
        };
        let later = Later {
            orders: orders.into(),
            sends,
            covers,
        };
        self.begin(later, window, cx)
    }

    fn begin(&mut self, later: Later, window: &mut Window, cx: &mut Context<Self>) -> Vec<Done> {
        self.end_typing(window, cx);
        self.series = None;
        (self.asked, self.missing) = (None, None);
        self.waiting = later;
        self.go_on(window, cx)
    }

    /// The person said, typed or pressed one of the numbers.
    pub fn answer(
        &mut self,
        number: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Done> {
        let Some(asked) = &self.asked else {
            return vec![Done::Not(NOTHING_ASKED.into())];
        };
        let count = asked.places.len();
        let Some(place) = number.checked_sub(1).and_then(|at| asked.places.get(at)) else {
            return vec![Done::Not(format!("Choose a number from 1 to {count}."))];
        };
        let (place, by) = (At::Area(*place), asked.by);
        if by == By::Person {
            return match self.goes_to(&place, window, cx) {
                Some(done) => done,
                None => self.hear(vec![Order::Area(Form::Box, place)], window, cx),
            };
        }
        self.asked = None;
        let before = self.work.sheet().clone();
        let mut all = self.work.answer_all(number);
        self.after(&before, window, cx);
        if self.may_go_on(&all, cx) {
            all.extend(self.go_on(window, cx));
        }
        all
    }

    /// Whether numbers wait for an answer, so that the app gives the next number to [`PhotoWindow::answer`].
    pub fn asks(&self) -> bool {
        self.asked.is_some()
    }

    /// The person does not want to choose, and what waited for that does not happen.
    pub fn forget_numbers(&mut self, cx: &mut Context<Self>) {
        self.asked = None;
        self.waiting.clear();
        cx.notify();
    }

    /// Whether an order waits for somebody who says where its place is. Then the app gives that to [`PhotoWindow::goes_to`].
    pub fn misses_a_place(&self) -> bool {
        self.missing.is_some()
    }

    /// Where something belongs whose name is not in the picture. Nothing if nobody has to know that.
    pub fn goes_to(
        &mut self,
        place: &At,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Vec<Done>> {
        let Missing { name, mut later } = self.missing.take()?;
        for order in &mut later.orders {
            *order = order.with_place(&name, place);
        }
        Some(self.begin(later, window, cx))
    }

    /// Everything with a name gets a number. A number is then where something goes, or the part that the next order is about.
    pub fn show_numbers(&mut self, cx: &mut Context<Self>) -> Done {
        let places = with_numbers(self.work.readable());
        if places.is_empty() {
            return Done::Not(NO_NAMES.into());
        }
        self.asked = Some(Asked {
            places: places.clone(),
            by: By::Person,
        });
        cx.notify();
        Done::WhichPlace(places)
    }

    /// What the app brings after [`Host::bring_picture`](crate::photo::Host::bring_picture), or nothing if there is none. Then what
    /// was said after it does not happen either.
    pub fn add_picture(
        &mut self,
        picture: Option<(Pixmap, f32)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Done> {
        if !std::mem::take(&mut self.brings) {
            return Vec::new(); // the person went on with something else
        }
        let Some((picture, scale)) = picture else {
            self.waiting.clear();
            return Vec::new();
        };
        let before = self.work.sheet().clone();
        let mut all = vec![self.work.add_picture(picture, scale)];
        self.after(&before, window, cx);
        if self.may_go_on(&all, cx) {
            all.extend(self.go_on(window, cx));
        }
        all
    }

    fn go_on(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<Done> {
        self.brings = false;
        let mut all = Vec::new();
        while let Some(first) = self.waiting.orders.pop_front() {
            if matches!(first, Order::Use(_)) && self.covers_less() {
                all.push(self.goes_nowhere());
                return all;
            }
            let mut orders = vec![first];
            if is_for_the_picture(&orders[0]) {
                let waiting = &mut self.waiting.orders;
                while let Some(next) = waiting.pop_front_if(|it| is_for_the_picture(it)) {
                    orders.push(next);
                }
            }
            let done = match &orders[..] {
                [Order::AddPicture(number)] => {
                    self.brings = true;
                    self.host.bring_picture(*number);
                    all.push(Done::AddPicture(*number));
                    return all;
                }
                [only] if !is_for_the_picture(only) => vec![self.carry_out(only, window, cx)],
                several => self.carry_out_together(several, window, cx),
            };
            self.miss(&orders, &done);
            let goes_on = self.may_go_on(&done, cx);
            all.extend(done);
            if !goes_on {
                return all;
            }
        }
        if self.waiting.sends.is_some() && self.covers_less() {
            all.push(self.goes_nowhere());
            return all;
        }
        if let Some(wish) = self.waiting.sends.take() {
            self.send(wish, cx);
            all.push(Done::ForTheApp(Use::Insert));
        }
        all
    }

    fn covers_less(&self) -> bool {
        let covers_it = |before: &Arc<Mark>| {
            let mut now = covers(self.work.sheet());
            now.any(|now| now == before)
        };
        !self.waiting.covers.iter().all(covers_it)
    }

    fn goes_nowhere(&mut self) -> Done {
        self.waiting.clear();
        Done::Not(COVERS_LESS.into())
    }

    fn send(&self, wish: Wish, cx: &mut Context<Self>) {
        let (finished, host) = (self.finished(cx), self.host.clone());
        cx.spawn(async move |_, _| {
            let (sheet, picture) = finished.await;
            host.send(wish, sheet, picture);
        })
        .detach();
    }

    /// If the last one failed, the next one may have been about what did not happen.
    fn may_go_on(&mut self, done: &[Done], cx: &mut Context<Self>) -> bool {
        let Some(last) = done.last() else {
            return true;
        };
        self.ask_if_needed(last, cx);
        if matches!(last, Done::Not(_)) {
            self.waiting.clear();
            return false;
        }
        self.asked.is_none()
    }

    /// Remembers what could not be done only because of a name.
    fn miss(&mut self, orders: &[Order], done: &[Done]) {
        let (Some(Done::Not(_)), Some(at)) = (done.last(), done.len().checked_sub(1)) else {
            return;
        };
        let Some(failed) = orders.get(at) else {
            return;
        };
        let names = failed.names().into_iter();
        let unknown = names.into_iter().find(|name| !self.work.knows(name));
        let rest = orders[at..].iter().chain(&self.waiting.orders);
        self.missing = unknown.map(|name| Missing {
            name,
            later: Later {
                orders: rest.cloned().collect(),
                ..self.waiting.clone()
            },
        });
    }

    pub fn ask_if_needed(&mut self, done: &Done, cx: &mut Context<Self>) {
        let places = match done {
            Done::WhichPlace(places) => places.clone(),
            Done::WhichMark(marks) => {
                let sheet = self.work.sheet();
                marks
                    .iter()
                    .filter_map(|id| sheet.marks.iter().find(|mark| mark.id == *id))
                    .map(|mark| area_of(mark, sheet.scale, &self.letters))
                    .collect()
            }
            _ => return,
        };
        self.asked = (!places.is_empty()).then_some(Asked {
            places,
            by: By::Editor,
        });
        cx.notify();
    }
}

/// What nobody should see or read.
fn covers(sheet: &Sheet) -> impl Iterator<Item = &Arc<Mark>> {
    let marks = sheet.marks.iter();
    marks.filter(|mark| matches!(mark.kind, Kind::Hide(_) | Kind::Simplify { .. }))
}

/// Otherwise the window does it, or the app.
fn is_for_the_picture(order: &Order) -> bool {
    !matches!(
        order,
        Order::Zoom(_)
            | Order::Grid(_)
            | Order::Snap(_)
            | Order::Take(_)
            | Order::KeepStyle(_)
            | Order::Style(_)
            | Order::Use(_)
            | Order::AddPicture(_)
    )
}

/// From the top left to the bottom right. If there are too many, the single words go first, because a button has a name that can be
/// seen and is what people mean most.
fn with_numbers(mut things: Vec<Thing>) -> Vec<Area> {
    things.retain(|thing| !thing.name.trim().is_empty());
    let is_word = |thing: &Thing| matches!(thing.kind, ThingKind::Word { .. });
    let begins = |thing: &Thing| matches!(thing.kind, ThingKind::Word { first: true });
    if things.len() > MOST_NUMBERS {
        things.retain(|thing| !is_word(thing) || begins(thing));
    }
    if things.len() > MOST_NUMBERS {
        things.sort_by_key(is_word);
        things.truncate(MOST_NUMBERS);
    }
    let mut places: Vec<Area> = Vec::new();
    for thing in things {
        // A button and the text on it are one place.
        let middle = thing.area.center();
        if !places.iter().any(|place| place.center() == middle) {
            places.push(thing.area);
        }
    }
    places.sort_by(|one, other| (one.y.total_cmp(&other.y)).then(one.x.total_cmp(&other.x)));
    places
}
