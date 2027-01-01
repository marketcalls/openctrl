//! An editor that does the few things that the window has to show, and an app that remembers what it was asked for.

use crate::photo::host::{Answer, Host, KeptStyle, LastPicture, OwnPicture};
use crate::photo::work::Work;
use openctrl_core::Wish;
use openctrl_core::editor::{
    Area, At, Color, Effect, EffectSetting, Order, Point, Setting, ShadowSetting, Shift, Tool, Use,
    Which,
};
use openctrl_picture::{
    About, Caption, Done, Frame, Grip, Hit, Kind, Letters, Listed, Mark, MarkId, Pixmap, Sheet,
    Style, Thing, ThingKind, Whole, WholeShadow,
};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;

/// Gray, with a control called "Book" from (600, 400) to (720, 434) and a text above it.
pub fn sheet(width: u32, height: u32) -> Sheet {
    let mut ground = Pixmap::new(width, height).unwrap();
    for pixel in ground.data_mut().as_chunks_mut::<4>().0 {
        pixel.copy_from_slice(&[200, 210, 220, 255]);
    }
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
        }),
    }
}

pub struct FakeWork {
    sheet: Sheet,
    before: Vec<Sheet>,
    after: Vec<Sheet>,
    tool: Tool,
    style: Style,
    chosen: Vec<MarkId>,
    part: Vec<Vec<Point>>,
    /// What the mouse draws or moves at the moment, and where it was.
    follows: Option<(MarkId, Point)>,
    next: u32,
    orders: Rc<RefCell<Vec<Order>>>,
    answers: Rc<RefCell<VecDeque<Done>>>,
    /// Those after one that had to ask.
    waiting: Vec<Order>,
}

pub type Orders = Rc<RefCell<Vec<Order>>>;
pub type Answers = Rc<RefCell<VecDeque<Done>>>;

impl FakeWork {
    pub fn new(sheet: Sheet) -> (FakeWork, Orders, Answers) {
        let (orders, answers) = (Orders::default(), Answers::default());
        let next = sheet.marks.iter().map(|mark| mark.id.0 + 1).max();
        let work = FakeWork {
            sheet,
            before: Vec::new(),
            after: Vec::new(),
            tool: Tool::Move,
            style: Style::of(Tool::Move),
            chosen: Vec::new(),
            part: Vec::new(),
            follows: None,
            next: next.unwrap_or(1),
            orders: orders.clone(),
            answers: answers.clone(),
            waiting: Vec::new(),
        };
        (work, orders, answers)
    }

    fn remember(&mut self) {
        self.before.push(self.sheet.clone());
        self.after.clear();
    }

    fn change(&mut self, change: impl Fn(&mut Mark)) {
        for mark in &mut self.sheet.marks {
            if self.chosen.contains(&mark.id) {
                change(Arc::make_mut(mark));
            }
        }
    }

    fn choose(&mut self, chosen: Vec<MarkId>) {
        self.chosen = chosen;
        if let [one, ..] = self.chosen[..]
            && let Some(mark) = self.sheet.marks.iter().find(|mark| mark.id == one)
        {
            self.style = mark.style.clone();
        }
    }

    fn put(&mut self, kind: Kind) -> MarkId {
        self.remember();
        let id = MarkId(self.next);
        self.next += 1;
        self.sheet.marks.push(Arc::new(Mark {
            id,
            kind,
            style: self.style.clone(),
            turned: 0.0,
            group: None,
            fixed: false,
        }));
        self.chosen = vec![id];
        id
    }

    fn area(&self, id: MarkId) -> Area {
        let mark = self.sheet.marks.iter().find(|mark| mark.id == id).unwrap();
        crate::photo::list::area_of(mark, 1.0, &openctrl_picture::Letters::new())
    }

    fn set(&mut self, settings: &[Setting]) {
        for setting in settings {
            let apply = |style: &mut Style| put_into(style, setting);
            apply(&mut self.style);
            self.change(|mark| apply(&mut mark.style));
        }
    }

    fn effect(&mut self, effect: Effect, settings: &[EffectSetting]) {
        let whole = &mut self.sheet.whole;
        match effect {
            Effect::Shadow => {
                let shadow = whole.shadow.get_or_insert(WholeShadow {
                    soft: 18.0,
                    distance: 12.0,
                    dark: 0.4,
                });
                for setting in settings {
                    if let EffectSetting::Soft(openctrl_core::editor::Amount::To(soft)) = setting {
                        shadow.soft = *soft;
                    }
                }
            }
            Effect::Caption => {
                let caption = whole.caption.get_or_insert(Caption {
                    date: false,
                    app: false,
                    words: String::new(),
                });
                for setting in settings {
                    match setting {
                        EffectSetting::Date(on) => caption.date = *on,
                        EffectSetting::App(on) => caption.app = *on,
                        EffectSetting::Words(words) => caption.words.clone_from(words),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    fn back(&mut self) -> Done {
        let Some(before) = self.before.pop() else {
            return Done::Not("There is nothing to take back.".into());
        };
        self.after.push(std::mem::replace(&mut self.sheet, before));
        let marks = &self.sheet.marks;
        self.chosen
            .retain(|id| marks.iter().any(|mark| mark.id == *id));
        Done::Changed("Taken back".into())
    }
}

fn put_into(style: &mut Style, setting: &Setting) {
    use openctrl_core::editor::Amount::To;
    match setting {
        Setting::Color(color) => style.color = *color,
        Setting::Inside(color) => style.inside = *color,
        Setting::Edge(color) => style.edge = *color,
        Setting::Width(To(width)) => style.width = *width,
        Setting::EdgeWidth(To(width)) => style.edge_width = *width,
        Setting::SeeThrough(To(percent)) => style.see_through = percent / 100.0,
        Setting::Curved(on) => style.curved = *on,
        Setting::Line(line) => style.line = *line,
        Setting::Start(tip) => style.start = *tip,
        Setting::End(tip) => style.end = *tip,
        Setting::Form(form) => style.form = *form,
        Setting::Words(words) => style.words.clone_from(words),
        Setting::Size(To(size)) => style.size = *size,
        Setting::Bold(on) => style.bold = *on,
        Setting::Cover(cover) => style.cover = *cover,
        Setting::Shadow(ShadowSetting::On(on)) => {
            style.shadow = on.then(openctrl_picture::Shadow::default);
        }
        _ => {}
    }
}

impl Work for FakeWork {
    fn sheet(&self) -> &Sheet {
        &self.sheet
    }

    fn tool(&self) -> Tool {
        self.tool
    }

    fn style(&self) -> &Style {
        &self.style
    }

    fn chosen(&self) -> &[MarkId] {
        &self.chosen
    }

    fn carry_out(&mut self, order: &Order) -> Done {
        self.orders.borrow_mut().push(order.clone());
        if let Some(answer) = self.answers.borrow_mut().pop_front() {
            return answer;
        }
        match order {
            Order::Take(tool) => {
                (self.tool, self.style) = (*tool, Style::of(*tool));
                (self.chosen, self.part) = (Vec::new(), Vec::new());
            }
            Order::Set { settings, .. } => {
                if !self.chosen.is_empty() {
                    self.remember();
                }
                self.set(settings);
            }
            Order::Put { .. } => {
                self.put(Kind::Simplify {
                    words: vec![self.sheet.things[0].area],
                    pictures: Vec::new(),
                });
            }
            Order::Choose(Which::All) => {
                self.choose(self.sheet.marks.iter().map(|mark| mark.id).collect());
            }
            Order::Choose(Which::Numbers(numbers)) => {
                let marks = &self.sheet.marks;
                let chosen = numbers.iter().filter_map(|number| marks.get(number - 1));
                self.choose(chosen.map(|mark| mark.id).collect());
            }
            Order::LetGo => (self.chosen, self.part) = (Vec::new(), Vec::new()),
            Order::Delete(which) => {
                self.remember();
                let marks = &self.sheet.marks;
                let gone = match which {
                    Which::Numbers(numbers) => {
                        numbers.iter().map(|number| marks[number - 1].id).collect()
                    }
                    _ => std::mem::take(&mut self.chosen),
                };
                self.sheet.marks.retain(|mark| !gone.contains(&mark.id));
                self.chosen.clear();
            }
            Order::Move(_, Shift::By(x, y)) => {
                self.remember();
                self.change(|mark| {
                    if let Kind::Shape(area) = &mut mark.kind {
                        (area.x, area.y) = (area.x + x, area.y + y);
                    }
                });
            }
            Order::Area(_, At::Area(area)) => {
                let corner = |x, y| Point { x, y };
                self.part = vec![vec![
                    corner(area.x, area.y),
                    corner(area.right(), area.y),
                    corner(area.right(), area.bottom()),
                    corner(area.x, area.bottom()),
                ]];
            }
            Order::Corners(corners) => self.part = vec![corners.clone()],
            Order::Effect(effect, settings) => {
                self.remember();
                self.effect(*effect, settings);
            }
            Order::TakeOff(Effect::Shadow) => {
                self.remember();
                self.sheet.whole.shadow = None;
            }
            Order::Undo(_) => return self.back(),
            Order::Redo(_) => {
                if let Some(after) = self.after.pop() {
                    self.before.push(std::mem::replace(&mut self.sheet, after));
                }
            }
            _ => {}
        }
        Done::Changed("Done".into())
    }

    fn carry_out_all(&mut self, orders: &[Order]) -> Vec<Done> {
        let mut all = Vec::new();
        for (at, order) in orders.iter().enumerate() {
            let done = self.carry_out(order);
            let goes_on = matches!(done, Done::Changed(_));
            all.push(done);
            if !goes_on {
                self.waiting = orders[at + 1..].to_vec();
                break;
            }
        }
        all
    }

    fn answer_all(&mut self, number: usize) -> Vec<Done> {
        let mut all = vec![Done::Changed(format!("Number {number}"))];
        let waiting = std::mem::take(&mut self.waiting);
        all.extend(self.carry_out_all(&waiting));
        all
    }

    fn knows(&self, name: &str) -> bool {
        self.sheet.things.iter().any(|thing| thing.name == name)
    }

    fn add_picture(&mut self, picture: Pixmap, _: f32) -> Done {
        Done::Changed(format!("{} wide", picture.width()))
    }

    fn know_picture(&mut self, _: &str, _: Arc<Pixmap>) {}

    fn use_letters(&mut self, _: Letters) {}

    fn can_undo(&self) -> bool {
        !self.before.is_empty()
    }

    fn can_redo(&self) -> bool {
        !self.after.is_empty()
    }

    fn press(&mut self, at: Point, reach: f32, _: bool) {
        if let Hit::Mark(mark) | Hit::Grip(mark, _) = self.hit(at, reach) {
            if !self.chosen.contains(&mark) {
                self.choose(vec![mark]);
            }
            self.remember();
            self.follows = Some((mark, at));
            return;
        }
        let kind = match self.tool {
            Tool::Arrow => Kind::Arrow {
                from: at,
                to: at,
                bend: None,
            },
            Tool::Text => Kind::Text { at, width: None },
            Tool::Shape => Kind::Shape(Area::between(at, at)),
            Tool::Steps => Kind::Step(at),
            _ => {
                (self.chosen, self.part) = (Vec::new(), Vec::new());
                return;
            }
        };
        self.follows = Some((self.put(kind), at));
    }

    fn drag(&mut self, to: Point, _: bool) {
        let Some((id, last)) = self.follows else {
            return;
        };
        self.follows = Some((id, to));
        let (x, y) = (to.x - last.x, to.y - last.y);
        let draws = self.tool != Tool::Move;
        self.change(|mark| match &mut mark.kind {
            Kind::Arrow { to: end, .. } => *end = to,
            Kind::Shape(area) if draws => {
                (area.width, area.height) = (area.width + x, area.height + y);
            }
            Kind::Shape(area) => (area.x, area.y) = (area.x + x, area.y + y),
            Kind::Text { at, .. } => *at = to,
            _ => {}
        });
    }

    fn release(&mut self) -> Option<Done> {
        self.follows.take()?;
        Some(Done::Changed("Put".into()))
    }

    fn hit(&self, at: Point, reach: f32) -> Hit {
        let mut marks = self.sheet.marks.iter().rev();
        let hit = marks.find(|mark| self.area(mark.id).grown(reach).has(at));
        hit.map_or(Hit::Nothing, |mark| Hit::Mark(mark.id))
    }

    fn frames(&self) -> Vec<Frame> {
        self.chosen
            .iter()
            .map(|id| {
                let mark = self.sheet.marks.iter().find(|mark| mark.id == *id).unwrap();
                let area = self.area(*id);
                let corner = |grip, x, y| (grip, Point { x, y });
                let grips = match &mark.kind {
                    Kind::Arrow { from, to, bend } => {
                        let bend = bend.map(|bend| (Grip::Bend, bend));
                        [(Grip::Start, *from), (Grip::End, *to)]
                            .into_iter()
                            .chain(bend)
                            .collect()
                    }
                    _ => vec![
                        corner(Grip::TopLeft, area.x, area.y),
                        corner(Grip::TopRight, area.right(), area.y),
                        corner(Grip::BottomLeft, area.x, area.bottom()),
                        corner(Grip::BottomRight, area.right(), area.bottom()),
                    ],
                };
                Frame {
                    mark: *id,
                    area,
                    turned: 0.0,
                    grips,
                }
            })
            .collect()
    }

    fn chosen_part(&self) -> Vec<Vec<Point>> {
        self.part.clone()
    }

    fn color_at(&self, at: Point) -> Option<Color> {
        let is_in = at.x >= 0.0 && at.y >= 0.0;
        let pixel = is_in.then(|| self.sheet.ground.pixel(at.x as u32, at.y as u32))??;
        Some(Color(pixel.red(), pixel.green(), pixel.blue()))
    }

    fn readable(&self) -> Vec<Thing> {
        self.sheet.things.to_vec()
    }

    fn readable_list(&self) -> Vec<Listed> {
        let marks = self.sheet.marks.iter().enumerate();
        let listed = marks.map(|(at, mark)| Listed {
            number: at + 1,
            id: mark.id,
            tool: mark.kind.tool(),
            name: mark.style.words.clone(),
            color: None,
            chosen: self.chosen.contains(&mark.id),
            fixed: mark.fixed,
            group: mark.group,
        });
        listed.collect()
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
    /// The numbers of the pictures that it is to bring.
    pub brings: RefCell<Vec<Option<usize>>>,
    /// What came of a number that was pressed.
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
            brings: RefCell::default(),
            went_on: RefCell::default(),
            library: Cell::default(),
            taken: Cell::default(),
            now: Cell::new([2027, 1, 1, 11, 0, 0]),
        }
    }
}

impl Host for FakeHost {
    fn use_it(&self, what: Use, _: Sheet, picture: Arc<Pixmap>, answer: Answer) {
        let used = (what, picture.width(), picture.height());
        self.used.borrow_mut().push(used);
        if self.waits.get() {
            return self.waiting.borrow_mut().push(answer);
        }
        let _ = answer.send(self.answers.borrow().clone());
    }

    fn send(&self, wish: Wish, _: Sheet, picture: Arc<Pixmap>) {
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
            picture: Arc::new(Pixmap::new(20, 20).unwrap()),
        });
    }

    fn bring_picture(&self, number: Option<usize>) {
        self.brings.borrow_mut().push(number);
    }

    fn went_on(&self, done: Vec<Done>) {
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
