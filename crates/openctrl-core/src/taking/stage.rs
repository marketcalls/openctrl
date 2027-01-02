//! A computer that does not exist: a display with a few windows, and a page in the front one that can be scrolled. It shows
//! exactly what its page is made of, so that a test can compare every pixel.

use super::{
    Camera, Display, NotTaken, Of, Shot, Shown, ShownWindow, Subject, Take, Taken, What, take,
};
use crate::action::{Action, Direction};
use crate::hands::PersonDid;
use crate::safety::{Approved, Question, Rules, Told};
use crate::scene::Scene;
use crate::screen::{
    Beyond, Control, ControlId, Desktop, InFront, Look, Picture, Place, Role, Running, Settled,
    Signal, Target, Trouble, Window, WindowId, Word,
};
use crate::task::{Consent, Hands, Person};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub fn place(x: f32, y: f32, width: f32, height: f32) -> Place {
    Place {
        x,
        y,
        width,
        height,
    }
}

pub fn app(name: &str, pid: u32) -> Running {
    Running {
        name: name.into(),
        id: format!("com.example.{}", name.to_lowercase()),
        pid,
    }
}

pub fn control(id: u32, role: Role, name: &str, place: Place) -> Control {
    Control {
        id: ControlId(id),
        role,
        name: name.into(),
        enabled: true,
        place,
        ..Control::default()
    }
}

/// What is on it, and what was done with it.
pub struct World {
    pub scale: f32,
    pub displays: Vec<Display>,
    /// From the front to the back. The first one has the keyboard.
    pub windows: Vec<Window>,
    /// The numbers of those that are only a menu or a palette.
    pub beside: Vec<u64>,
    /// These open just when a picture is taken, the last one first, one for each picture.
    pub late: Vec<Window>,
    /// Of the window in front, where they are on the screen now.
    pub controls: Vec<Control>,
    pub long: Option<Long>,
    /// Recognized in every picture that has the middle of it.
    pub words: Vec<Vec<Word>>,
    /// What a look runs into.
    pub look_fails: Option<Trouble>,
    /// The processes of browsers that do not answer in time. A look has none of their windows.
    pub silent: Vec<u32>,
    pub asked: Vec<Subject>,
    pub scrolled: Vec<(Direction, f32)>,
    /// After so many steps of the wheel, this happens.
    pub then: HashMap<usize, Happens>,
    pub did: PersonDid,
    /// When the person clicked into the window that is in front now.
    pub clicked_here: Option<Instant>,
    /// How often openctrl put its window in front again.
    pub came_back: usize,
}

#[derive(Clone, Debug)]
pub enum Happens {
    Stop,
    /// The window behind comes to the front.
    Other,
    /// The person clicks into the window behind.
    Away,
    /// The page becomes longer.
    Loads,
}

/// A page in the front window. In points, one row of it is `scale` pixels high.
pub struct Long {
    /// Where one sees it on the screen.
    pub view: Place,
    /// Everything that it holds by now, and what it will hold. In pixels.
    pub rows: usize,
    pub later: usize,
    /// How far it is scrolled, in pixels.
    pub offset: usize,
    /// So many pixels at the top and at the bottom stay.
    pub header: usize,
    pub footer: usize,
    /// The wheel goes so much farther than it was told to.
    pub faster: f32,
    /// In the points of the page.
    pub controls: Vec<(Role, &'static str, Place)>,
}

/// A color for every place of a page, with something like lines of text.
pub fn pixel_of_page(x: usize, row: usize) -> [u8; 4] {
    let (line, inside) = (row / 20, row % 20);
    let mut dice = (line as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (x as u64 / 3);
    dice ^= dice >> 29;
    dice = dice.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    dice ^= dice >> 32;
    let is_ink = (4..14).contains(&inside) && dice.is_multiple_of(3) && x > 10;
    let has_strokes = (dice >> 8).is_multiple_of(2) || inside < 9;
    match is_ink && has_strokes {
        true => [20, 30, 60, 255],
        false => [255, 255, 255, 255],
    }
}

const HEADER: [u8; 4] = [200, 60, 60, 255];
const FOOTER: [u8; 4] = [60, 160, 60, 255];

/// Made once for each width, because a test without optimization is slow.
fn page(width: usize, rows: usize) -> Arc<Vec<u8>> {
    static PAGES: Mutex<Vec<(usize, Arc<Vec<u8>>)>> = Mutex::new(Vec::new());
    let mut pages = PAGES.lock().unwrap();
    let is_it = |it: &&(usize, Arc<Vec<u8>>)| it.0 == width && it.1.len() >= width * rows * 4;
    if let Some((_, page)) = pages.iter().find(is_it) {
        return page.clone();
    }
    let all = (0..rows).flat_map(|row| (0..width).flat_map(move |x| pixel_of_page(x, row)));
    let page = Arc::new(all.collect::<Vec<u8>>());
    pages.push((width, page.clone()));
    page
}

impl Long {
    fn most(&self, height: usize) -> usize {
        self.rows.saturating_sub(height)
    }

    fn draw(&self, on: &mut Canvas) {
        let (columns, rows) = on.part(self.view);
        let (width, height) = (columns.len(), rows.len());
        let page = page(width, self.rows.max(self.offset + height));
        on.fill(self.view, [255; 4]);
        for (y, row) in rows.enumerate() {
            let from = (y + self.offset) * width * 4;
            let line = if y < self.header {
                HEADER.repeat(width)
            } else if y >= height - self.footer {
                FOOTER.repeat(width)
            } else {
                page[from..from + width * 4].to_vec()
            };
            let to = (row * on.width + columns.start) * 4;
            on.rgba[to..to + width * 4].copy_from_slice(&line);
        }
    }
}

/// A picture that is being made.
struct Canvas {
    place: Place,
    scale: f32,
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

impl Canvas {
    fn new(place: Place, scale: f32) -> Canvas {
        let size = |points: f32| (points * scale).round() as usize;
        let (width, height) = (size(place.width), size(place.height));
        Canvas {
            place,
            scale,
            width,
            height,
            rgba: [0, 0, 0, 255].repeat(width * height),
        }
    }

    /// The columns and the rows of it, in pixels.
    fn part(&self, place: Place) -> (Range<usize>, Range<usize>) {
        let pixel = |points: f32, most: usize| {
            (points * self.scale).round().clamp(0.0, most as f32) as usize
        };
        let (x, y) = (place.x - self.place.x, place.y - self.place.y);
        (
            pixel(x, self.width)..pixel(x + place.width, self.width),
            pixel(y, self.height)..pixel(y + place.height, self.height),
        )
    }

    fn fill(&mut self, place: Place, color: [u8; 4]) {
        let (columns, rows) = self.part(place);
        for row in rows {
            let from = (row * self.width + columns.start) * 4;
            let line = &mut self.rgba[from..from + columns.len() * 4];
            line.copy_from_slice(&color.repeat(columns.len()));
        }
    }
}

impl World {
    pub fn front(&self) -> &Window {
        &self.windows[0]
    }

    fn shown(&self) -> Vec<ShownWindow> {
        let shown = self.windows.iter().map(|it| ShownWindow {
            number: it.id.0,
            app: it.app.clone(),
            title: it.title.clone(),
            place: it.place,
            is_beside: self.beside.contains(&it.id.0),
        });
        shown.collect()
    }

    /// Each window has its number as its color, and where there is none it is black.
    fn shoot(&mut self, subject: &Subject) -> Result<Shot, Trouble> {
        self.asked.push(subject.clone());
        self.windows.extend(self.late.pop());
        let is_seen = |it: &&Window| match subject.of {
            Of::Window(number) => it.id.0 == number,
            _ => !subject.without.contains(&it.id.0),
        };
        let windows: Vec<_> = self.windows.iter().filter(is_seen).collect();
        let whole = match subject.of {
            Of::Window(_) => windows.first().ok_or(Trouble::Gone)?.place,
            Of::Area(place) => place,
            Of::Screen => self.displays[0].place,
        };
        let mut canvas = Canvas::new(whole, self.scale);
        for window in windows.iter().rev() {
            canvas.fill(window.place, [window.id.0 as u8, 100, 100, 255]);
            if let Some(long) = self.long.as_ref().filter(|_| window.id == self.front().id) {
                long.draw(&mut canvas);
            }
        }
        let size = (canvas.width as u32, canvas.height as u32);
        Shot::of_one(size, canvas.rgba, whole, self.scale).ok_or(Trouble::Gone)
    }

    fn look(&mut self) -> Look {
        let window = self.front().clone();
        let mut controls = self.controls.clone();
        if let Some(long) = &self.long {
            let scrolled = long.offset as f32 / self.scale;
            let height = (long.view.height * self.scale) as usize;
            let mut page = control(900, Role::Group, "", long.view);
            page.frame = true;
            page.beyond = Beyond {
                above: long.offset > 0,
                below: long.offset < long.most(height),
            };
            controls.push(page);
            for (index, (role, name, at)) in long.controls.iter().enumerate() {
                let at = Place {
                    x: long.view.x + at.x,
                    y: long.view.y + at.y - scrolled,
                    ..*at
                };
                let id = 901 + index as u32 + self.scrolled.len() as u32 * 50;
                controls.push(control(id, *role, name, at));
            }
        }
        let others = self.windows[1..].iter();
        let others = others.filter(|it| !self.silent.contains(&it.app.pid));
        Look {
            front: window.app.clone(),
            others: others.cloned().collect(),
            silent_browsers: self.silent.clone(),
            window: Some(window),
            controls,
            ..Look::default()
        }
    }

    fn scroll(&mut self, direction: Direction, pages: f32) {
        self.scrolled.push((direction, pages));
        let Some(long) = &mut self.long else {
            return;
        };
        let height = (long.view.height * self.scale) as usize;
        let rows = (pages * height as f32 * long.faster) as usize;
        long.offset = match direction {
            Direction::Down => (long.offset + rows).min(long.most(height)),
            _ => long.offset.saturating_sub(rows),
        };
    }
}

#[derive(Clone)]
pub struct Stage {
    pub world: Arc<Mutex<World>>,
    pub signal: Signal,
}

impl Desktop for Stage {
    fn look(&mut self, _: bool) -> Result<Look, Trouble> {
        let mut world = self.world();
        match world.look_fails.clone() {
            Some(trouble) => Err(trouble),
            None => Ok(world.look()),
        }
    }

    fn words(&mut self, picture: &Picture) -> Result<Vec<Vec<Word>>, Trouble> {
        let is_in = |line: &&Vec<Word>| {
            line.iter().all(|it| {
                let (x, y) = (
                    it.place.x + it.place.width / 2.0,
                    it.place.y + it.place.height / 2.0,
                );
                picture.place.has(x, y)
            })
        };
        Ok(self.world().words.iter().filter(is_in).cloned().collect())
    }

    fn find(&mut self, action: &Action, look: &Look) -> Result<Target, Trouble> {
        let control = match action {
            Action::Scroll { control, .. } => control,
            Action::FocusWindow(id) => {
                let world = self.world();
                let window = world.windows.iter().find(|it| it.id == *id);
                let window = window.ok_or(Trouble::Gone)?;
                return Ok(Target {
                    app: window.app.clone(),
                    window: Some(window.clone()),
                    ..Target::default()
                });
            }
            _ => panic!("only the wheel is used for a picture, and not {action:?}"),
        };
        let now = self.world().look();
        let is_it = |it: &&Control| Some(it.id) == *control;
        if control.is_some() && !now.controls.iter().any(|it| is_it(&it)) {
            return Err(Trouble::Gone);
        }
        Ok(Target {
            app: look.front.clone(),
            window: look.window.clone(),
            control: now.controls.iter().find(is_it).cloned(),
            ..Target::default()
        })
    }

    fn act(&mut self, approved: Approved, signal: &Signal) -> Result<Option<String>, Trouble> {
        signal.check()?;
        let mut world = self.world();
        let meant = approved.target().window.as_ref().map(|it| it.id);
        let (direction, pages) = match *approved.action() {
            Action::Scroll {
                direction, pages, ..
            } => (direction, pages),
            Action::FocusWindow(_) => {
                let at = world.windows.iter().position(|it| Some(it.id) == meant);
                let window = world.windows.remove(at.ok_or(Trouble::Gone)?);
                world.windows.insert(0, window);
                world.clicked_here = None;
                world.came_back += 1;
                return Ok(None);
            }
            _ => return Err(Trouble::Gone),
        };
        assert_eq!(Some(world.front().id), meant, "the wheel in another window");
        world.scroll(direction, pages);
        let count = world.scrolled.len();
        match world.then.remove(&count) {
            Some(Happens::Stop) => signal.stop(),
            Some(Happens::Other) => world.windows.swap(0, 1),
            Some(Happens::Away) => {
                world.windows.swap(0, 1);
                world.did.clicked = Some(Instant::now());
                world.clicked_here = world.did.clicked;
            }
            Some(Happens::Loads) => {
                if let Some(long) = &mut world.long {
                    long.rows += long.later;
                }
            }
            None => {}
        }
        Ok(None)
    }

    fn in_front(&mut self) -> Option<InFront> {
        let world = self.world();
        world.windows.first().map(|it| InFront {
            pid: it.app.pid,
            window: it.id.0,
        })
    }

    fn person_did(&mut self) -> PersonDid {
        self.world().did
    }

    fn person_clicked_here(&mut self) -> Option<Instant> {
        self.world().clicked_here
    }

    fn settle(&mut self, _: Duration) -> Settled {
        Settled::Quiet
    }
}

impl Camera for Stage {
    fn shown(&mut self) -> Result<Shown, Trouble> {
        let world = self.world();
        Ok(Shown {
            displays: world.displays.clone(),
            windows: world.shown(),
            around: Vec::new(),
        })
    }

    fn shoot(&mut self, subject: &Subject) -> Result<Shot, Trouble> {
        self.world().shoot(subject)
    }

    fn now(&self) -> [i32; 6] {
        [2027, 1, 1, 9, 30, 0]
    }
}

struct Nobody;

impl Person for Nobody {
    fn show(&mut self, _: Scene) {}

    fn allows(&mut self, question: &Question, _: bool, _: &Signal) -> Consent {
        panic!("nobody is asked for a picture: {}", question.title);
    }

    fn answers(&mut self, _: &str, _: &str, _: &[String], _: &Signal) -> Option<crate::Wish> {
        None
    }

    fn wait_for_resume(&mut self, signal: &Signal) {
        signal.resume();
    }

    fn added(&mut self) -> Vec<crate::Wish> {
        vec![]
    }
}

impl Stage {
    /// A display of 800 x 600 points, a window of an app called Notes in front, and one called Mail behind it.
    pub fn new(scale: f32) -> Stage {
        let window = |id: u64, name: &str, place: Place| Window {
            id: WindowId(id),
            app: app(name, 100 + id as u32),
            title: format!("{name} window"),
            place,
            ..Window::default()
        };
        let world = World {
            scale,
            displays: vec![Display {
                place: place(0.0, 0.0, 800.0, 600.0),
                scale,
            }],
            windows: vec![
                window(1, "Notes", place(100.0, 100.0, 300.0, 200.0)),
                window(2, "Mail", place(300.0, 200.0, 400.0, 300.0)),
            ],
            beside: Vec::new(),
            late: Vec::new(),
            controls: vec![
                control(1, Role::Button, "Save", place(110.0, 110.0, 60.0, 20.0)),
                control(2, Role::Button, "Cancel", place(180.0, 110.0, 60.0, 20.0)),
                control(
                    3,
                    Role::TextField,
                    "Title",
                    place(110.0, 150.0, 200.0, 20.0),
                ),
                control(4, Role::CheckBox, "Shared", place(110.0, 180.0, 80.0, 20.0)),
            ],
            long: None,
            words: Vec::new(),
            look_fails: None,
            silent: Vec::new(),
            asked: Vec::new(),
            scrolled: Vec::new(),
            then: HashMap::new(),
            did: PersonDid::default(),
            clicked_here: None,
            came_back: 0,
        };
        Stage {
            world: Arc::new(Mutex::new(world)),
            signal: Signal::default(),
        }
    }

    pub fn world(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap()
    }

    pub fn take(&self, what: What) -> Result<Taken, NotTaken> {
        self.take_with(&Take::of(what), &[])
    }

    pub fn take_with(&self, wanted: &Take, hidden: &[&str]) -> Result<Taken, NotTaken> {
        let rules = Rules {
            hidden: hidden.iter().map(ToString::to_string).collect(),
            agent: None,
        };
        let told = Told {
            words: Some("take a picture".into()),
            ..Told::default()
        };
        let (mut desktop, mut camera) = (self.clone(), self.clone());
        let mut hands = Hands {
            desktop: &mut desktop,
            person: &mut Nobody,
            judge: &|action, target, told| rules.judge(action, target, told),
            signal: &self.signal,
            presenter: None,
            did: false,
            entered: false,
        };
        take(wanted, &told, &rules, &mut hands, &mut camera)
    }
}
