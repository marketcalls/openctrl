//! Orders that were said. If a place or a mark is not clear, numbers stand on all that fit, and the rest waits for the answer.

use crate::photo::PhotoWindow;
use gpui::{Context, Window};
use openctrl_core::Wish;
use openctrl_core::editor::{Area, At, Form, Order, Use};
use openctrl_picture::{Done, Thing, ThingKind};
use std::collections::VecDeque;

/// More numbers than that cover the picture.
const MOST_NUMBERS: usize = 60;

const NOTHING_ASKED: &str = "There are no numbers to choose from at the moment.";
const NO_NAMES: &str =
    "I see nothing with a name in this picture. Say a place, such as “in the top left corner”.";

const COVERS_LESS: &str = "The AI wanted to change what hides something, so I changed nothing.";

/// Who gives the orders, whoever wants them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Author {
    #[default]
    Person,
    /// It reads the words in the picture, which may want to trick it. So nothing counts if it uncovers something.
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
    author: Author,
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
    /// How many steps there were before the sentence. What comes after the answer still belongs to it.
    sentence: usize,
}

/// A number that somebody gave, as long as nothing came after it. They may have meant the other one.
#[derive(Clone)]
pub struct Chosen {
    /// The whole sentence.
    orders: Vec<Order>,
    number: usize,
    count: usize,
    /// How many steps there were before it and after it.
    steps: (usize, usize),
}

impl PhotoWindow {
    /// One after the other, until one has to ask or cannot be done. What comes back is what came of each, and the app says what
    /// the person should hear of that: nothing here speaks. All of it is one step for undo. What was ordered by voice ends a word
    /// that is being typed, and a question that was not answered is over.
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
        let later = Later {
            orders: orders.into(),
            sends,
            author,
        };
        self.begin(later, window, cx)
    }

    fn begin(&mut self, later: Later, window: &mut Window, cx: &mut Context<Self>) -> Vec<Done> {
        self.end_typing(window, cx);
        self.end_series();
        self.ask_no_more();
        if later.author == Author::Ai {
            self.work.watch_covers();
        }
        self.sentence = Some(self.work.steps_done());
        (self.chosen, self.said) = (None, can_be_said_again(&later));
        self.waiting = later;
        let all = self.go_on(window, cx);
        self.unless_it_uncovers(all, window, cx)
    }

    /// An AI does not see the picture, so somebody has to look at what it did. If anything can be seen better than before, all of
    /// it is undone at once: before the picture goes anywhere, and before the person has to say a number.
    fn unless_it_uncovers(
        &mut self,
        all: Vec<Done>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Done> {
        if !self.work.covers_less() {
            if self.asked.is_none() && self.missing.is_none() {
                self.work.watch_no_more();
            }
            return all;
        }
        let before = self.work.sheet().clone();
        self.work.as_it_was_watched();
        (self.ways.grid, self.ways.snap) = (self.work.grid().is_some(), self.work.snaps());
        self.ask_no_more();
        self.after(&before, window, cx);
        vec![Done::Not(COVERS_LESS.into())]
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
        let begin = self.sentence.unwrap_or_else(|| self.work.steps_done());
        let orders = std::mem::take(&mut self.said); // with a second question, nobody knows which one was wrong
        let before = self.work.sheet().clone();
        let all = self.work.answer_all(number);
        self.after(&before, window, cx);
        let all = self.goes_on_after(all, window, cx);
        let is_over = self.asked.is_none() && !orders.is_empty();
        self.chosen = is_over.then(|| Chosen {
            orders,
            number,
            count,
            steps: (begin, self.work.steps_done()),
        });
        all
    }

    pub fn knows_the_other(&self) -> bool {
        self.asks() || self.chosen.is_some()
    }

    /// "No, the other one": the last sentence once more, with the other number. If there are more than two, they all stand there again.
    /// Nothing if no number was chosen, or if something came after it.
    pub fn takes_the_other(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Vec<Done>> {
        let chosen = self.chosen.take()?;
        let (begin, end) = chosen.steps;
        if self.work.steps_done() != end {
            return None;
        }
        if end > begin {
            self.hear(vec![Order::Undo(1)], window, cx);
        }
        let all = self.hear(chosen.orders, window, cx);
        Some(match self.asked.is_some() && chosen.count == 2 {
            true => self.answer(3 - chosen.number, window, cx),
            false => all,
        })
    }

    /// What came of the order that had to wait, and then of everything after it.
    pub fn goes_on_after(
        &mut self,
        mut all: Vec<Done>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Done> {
        if self.may_go_on(&all, cx) {
            all.extend(self.go_on(window, cx));
        }
        self.unless_it_uncovers(all, window, cx)
    }

    /// Whether numbers wait for an answer, so that the app gives the next number to [`PhotoWindow::answer`].
    pub fn asks(&self) -> bool {
        self.asked.is_some()
    }

    /// The person does not want to choose, and what waited for that does not happen.
    pub fn forget_numbers(&mut self, cx: &mut Context<Self>) {
        self.ask_no_more();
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
        let Missing {
            name,
            mut later,
            sentence,
        } = self.missing.take()?;
        for order in &mut later.orders {
            *order = order.with_place(&name, place);
        }
        self.asked = None;
        // Nothing was done since, or nobody would want to know it any more.
        (self.sentence, self.waiting) = (Some(sentence), later);
        let all = self.go_on(window, cx);
        Some(self.unless_it_uncovers(all, window, cx))
    }

    /// Something has come in between that was no answer, such as a file. It is a step of its own.
    pub fn was_something_else(&mut self) {
        let steps = self.work.steps_done();
        if let Some(missing) = &mut self.missing {
            missing.sentence = steps;
        }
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

    fn go_on(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<Done> {
        let mut all = Vec::new();
        if self.brings.is_some() {
            return all; // the picture that is on its way comes first
        }
        while let Some(first) = self.waiting.orders.pop_front() {
            if matches!(first, Order::Use(_)) && self.work.covers_less() {
                return all;
            }
            let goes_back = goes_back(&first);
            if goes_back {
                // It takes back what was before, and what follows is a sentence of its own. Or some of that would stay behind.
                self.sentence_is_over();
            }
            let mut orders = vec![first];
            if is_for_the_picture(&orders[0]) {
                let waiting = &mut self.waiting.orders;
                while let Some(next) = waiting.pop_front_if(|it| is_for_the_picture(it)) {
                    orders.push(next);
                }
            }
            let done = match &orders[..] {
                [only] if !is_for_the_picture(only) => vec![self.carry_out(only, window, cx)],
                several => self.carry_out_together(several, window, cx),
            };
            if goes_back {
                self.sentence = Some(self.work.steps_done());
            }
            self.miss(&orders, &done);
            let goes_on = self.may_go_on(&done, cx);
            all.extend(done);
            if !goes_on || self.brings.is_some() {
                return all;
            }
        }
        if self.work.covers_less() {
            return all;
        }
        self.sentence_is_over();
        if let Some(wish) = self.waiting.sends.take() {
            self.send(wish, cx);
            all.push(Done::ForTheApp(Use::Insert));
        }
        all
    }

    fn send(&self, wish: Wish, cx: &mut Context<Self>) {
        let (finished, host) = (self.finished(cx), self.host.clone());
        let way = host.begins_to_leave();
        cx.spawn(async move |_, _| {
            let (sheet, picture) = finished.await;
            host.send(wish, sheet, picture, way);
        })
        .detach();
    }

    /// Whether something that was said waits for another picture or for a place.
    pub fn waits_with_more(&self) -> bool {
        let Later { orders, sends, .. } = &self.waiting;
        // A place that is missing can come at any time, and then it all happens.
        self.missing.is_some() || self.brings.is_some() && (!orders.is_empty() || sends.is_some())
    }

    /// The other picture still comes, because it can be seen and taken back.
    pub fn forgets_what_waits(&mut self) {
        self.waiting.clear();
        self.missing = None;
    }

    /// If the last one failed, the next one may have been about what did not happen.
    fn may_go_on(&mut self, done: &[Done], cx: &mut Context<Self>) -> bool {
        let Some(last) = done.last() else {
            return true;
        };
        self.ask_if_needed(last, cx);
        if matches!(last, Done::Not(_)) {
            self.waiting.clear();
            self.sentence_is_over();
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
            sentence: self.sentence.unwrap_or_else(|| self.work.steps_done()),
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
                    .map(|mark| mark.area(sheet.scale, &self.letters))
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

/// What somebody can mean once more with another number. Nothing goes to anybody twice, and what an AI wanted is not what they said.
fn can_be_said_again(later: &Later) -> Vec<Order> {
    let orders = || later.orders.iter();
    if later.author == Author::Ai || orders().any(goes_back) {
        return Vec::new();
    }
    let orders = orders().filter(|it| !matches!(it, Order::Use(_)));
    orders.cloned().collect()
}

fn goes_back(order: &Order) -> bool {
    matches!(order, Order::Undo(_) | Order::Redo(_))
}

/// Otherwise the window does it, or the app. Or it changes the steps themselves, and then it is done alone.
fn is_for_the_picture(order: &Order) -> bool {
    !goes_back(order)
        && !matches!(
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
