//! The editor with somebody who writes down what it is ordered to do, and an app that remembers what it was asked for.

use crate::on_its_way::{Leaving, OnItsWay};
use crate::photo::host::{Another, Answer, Brought, Host, KeptStyle, LastPicture, OwnPicture};
use crate::photo::work::Work;
use openctrl_core::Wish;
use openctrl_core::editor::{Area, Order, Use};
use openctrl_picture::{About, Done, Editor, Letters, Pixmap, Sheet, Thing, ThingKind, Whole};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ops::{Deref, DerefMut};
use std::rc::Rc;
use std::sync::Arc;

/// Gray, with a control called "Book" from (600, 400) to (720, 434) and a text above it.
pub fn sheet(width: u32, height: u32) -> Sheet {
    let ground = one_color(width, height, [200, 210, 220, 255]);
    let thing = |name: &str, kind, x, y, width, height| Thing {
        name: name.into(),
        kind,
        area: Area {
            x,
            y,
            width,
            height,
        },
    };
    Sheet {
        ground: Arc::new(ground),
        scale: 1.0,
        things: Arc::new([
            thing("Heron cabin", ThingKind::Text, 26.0, 314.0, 150.0, 30.0),
            thing("Book", ThingKind::Control, 600.0, 400.0, 120.0, 34.0),
            thing("Your mail", ThingKind::Control, 356.0, 400.0, 232.0, 34.0),
        ]),
        marks: Vec::new(),
        whole: Whole::default(),
        about: Arc::new(About {
            app: "Browser".into(),
            title: "Heron cabin".into(),
            taken: [2027, 1, 1, 10, 42, 0],
            unread: None,
        }),
    }
}

pub fn one_color(width: u32, height: u32, color: [u8; 4]) -> Pixmap {
    let mut picture = Pixmap::new(width, height).unwrap();
    for pixel in picture.data_mut().as_chunks_mut::<4>().0 {
        pixel.copy_from_slice(&color);
    }
    picture
}

pub type Orders = Rc<RefCell<Vec<Order>>>;
pub type Answers = Rc<RefCell<VecDeque<Done>>>;

/// The real editor, and everything that it is ordered to do is written down.
pub struct Watched {
    editor: Editor,
    orders: Orders,
    answers: Answers,
    /// Those after one for which the test asked.
    waiting: Vec<Order>,
}

impl Watched {
    pub fn new(sheet: Sheet, letters: Letters) -> (Watched, Orders, Answers) {
        let (orders, answers) = (Orders::default(), Answers::default());
        let mut editor = Editor::new(sheet, letters);
        // Places stay where the test puts them. Snapping has tests of its own.
        editor.carry_out(&Order::Snap(false));
        let watched = Watched {
            editor,
            orders: orders.clone(),
            answers: answers.clone(),
            waiting: Vec::new(),
        };
        (watched, orders, answers)
    }
}

impl Deref for Watched {
    type Target = Editor;

    fn deref(&self) -> &Editor {
        &self.editor
    }
}

impl DerefMut for Watched {
    fn deref_mut(&mut self) -> &mut Editor {
        &mut self.editor
    }
}

impl Work for Watched {
    fn carry_out(&mut self, order: &Order) -> Done {
        self.orders.borrow_mut().push(order.clone());
        let answer = self.answers.borrow_mut().pop_front();
        answer.unwrap_or_else(|| self.editor.carry_out(order))
    }

    fn try_out(&mut self, order: &Order) -> Done {
        self.orders.borrow_mut().push(order.clone());
        self.editor.try_out(order)
    }

    fn carry_out_all(&mut self, orders: &[Order]) -> Vec<Done> {
        let Some((first, rest)) = orders.split_first() else {
            return Vec::new();
        };
        let answer = self.answers.borrow_mut().pop_front();
        let Some(answer) = answer else {
            let all = self.editor.carry_out_all(orders);
            let heard = orders.iter().take(all.len()); // it did not come to the others
            self.orders.borrow_mut().extend(heard.cloned());
            return all;
        };
        self.orders.borrow_mut().push(first.clone());
        let mut all = vec![answer];
        match &all[0] {
            Done::Not(_) => {}
            Done::WhichPlace(_) | Done::WhichMark(_) => self.waiting = rest.to_vec(),
            _ => all.extend(self.carry_out_all(rest)),
        }
        all
    }

    fn answer_all(&mut self, number: usize) -> Vec<Done> {
        if !self.editor.waiting().is_empty() {
            return self.editor.answer_all(number);
        }
        // The test asked, not the editor.
        let mut all = vec![Done::Changed(format!("Number {number}"))];
        let waiting = std::mem::take(&mut self.waiting);
        all.extend(self.carry_out_all(&waiting));
        all
    }
}

pub struct FakeHost {
    /// What was done with the finished picture, and how large that was.
    pub used: RefCell<Vec<(Use, u32, u32)>>,
    /// What the app answers to it.
    pub answers: RefCell<Result<(), String>>,
    /// It takes its time, and the answers wait here.
    pub waits: Cell<bool>,
    pub waiting: RefCell<Vec<Answer>>,
    pub told: RefCell<Vec<String>>,
    pub styles: RefCell<Vec<KeptStyle>>,
    pub keeps: RefCell<Result<(), String>>,
    pub last: RefCell<Vec<LastPicture>>,
    pub opened: RefCell<Vec<u64>>,
    pub closed: RefCell<Vec<Sheet>>,
    pub own: RefCell<Vec<OwnPicture>>,
    pub words: RefCell<Vec<String>>,
    /// What was said about it, and how wide it was.
    pub sent: RefCell<Vec<(String, u32)>>,
    /// Which other pictures the window wanted, and who waits for one.
    pub wanted: RefCell<Vec<Another>>,
    pub brought: RefCell<Vec<Brought>>,
    /// What came of a number that was pressed, or of another picture.
    pub went_on: RefCell<Vec<Vec<Done>>>,
    pub library: Cell<usize>,
    pub taken: Cell<usize>,
    pub now: Cell<[i32; 6]>,
}

impl Default for FakeHost {
    fn default() -> FakeHost {
        FakeHost {
            used: RefCell::default(),
            answers: RefCell::new(Ok(())),
            waits: Cell::default(),
            waiting: RefCell::default(),
            told: RefCell::default(),
            styles: RefCell::default(),
            keeps: RefCell::new(Ok(())),
            last: RefCell::default(),
            opened: RefCell::default(),
            closed: RefCell::default(),
            own: RefCell::default(),
            words: RefCell::default(),
            sent: RefCell::default(),
            wanted: RefCell::default(),
            brought: RefCell::default(),
            went_on: RefCell::default(),
            library: Cell::default(),
            taken: Cell::default(),
            now: Cell::new([2027, 1, 1, 11, 0, 0]),
        }
    }
}

impl Host for FakeHost {
    fn begins_to_leave(&self) -> OnItsWay {
        Leaving::default().begins()
    }

    fn use_it(&self, what: Use, _: Sheet, picture: Arc<Pixmap>, _: OnItsWay, answer: Answer) {
        let used = (what, picture.width(), picture.height());
        self.used.borrow_mut().push(used);
        if self.waits.get() {
            return self.waiting.borrow_mut().push(answer);
        }
        let _ = answer.send(self.answers.borrow().clone());
    }

    fn send(&self, wish: Wish, _: Sheet, picture: Arc<Pixmap>, _: OnItsWay) {
        self.sent.borrow_mut().push((wish.words, picture.width()));
    }

    fn copy_words(&self, words: String, answer: Answer) {
        self.words.borrow_mut().push(words);
        let _ = answer.send(self.answers.borrow().clone());
    }

    fn last_pictures(&self) -> Vec<LastPicture> {
        self.last.borrow().clone()
    }

    fn open_picture(&self, number: u64) {
        self.opened.borrow_mut().push(number);
    }

    fn show_library(&self) {
        self.library.set(self.library.get() + 1);
    }

    fn take_another(&self) {
        self.taken.set(self.taken.get() + 1);
    }

    fn own_styles(&self) -> Vec<KeptStyle> {
        self.styles.borrow().clone()
    }

    fn keep_styles(&self, styles: &[KeptStyle]) -> Result<(), String> {
        self.keeps.borrow().clone()?;
        *self.styles.borrow_mut() = styles.to_vec();
        Ok(())
    }

    fn own_pictures(&self) -> Vec<OwnPicture> {
        self.own.borrow().clone()
    }

    fn add_own_picture(&self) {
        self.own.borrow_mut().push(OwnPicture {
            name: "Our sign".into(),
            picture: Arc::new(one_color(30, 20, [255, 0, 0, 255])),
        });
    }

    fn bring_picture(&self, which: Another, answer: Brought) {
        self.wanted.borrow_mut().push(which);
        self.brought.borrow_mut().push(answer);
    }

    /// As in the app, the person hears why it did not go on.
    fn went_on(&self, done: Vec<Done>) {
        if let Some(Done::Not(why)) = done.last() {
            self.tell(why);
        }
        self.went_on.borrow_mut().push(done);
    }

    fn now(&self) -> [i32; 6] {
        self.now.get()
    }

    fn tell(&self, words: &str) {
        self.told.borrow_mut().push(words.into());
    }

    fn closed(&self, sheet: Sheet) {
        self.closed.borrow_mut().push(sheet);
    }
}
