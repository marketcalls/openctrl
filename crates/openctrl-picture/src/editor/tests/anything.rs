//! Thousands of orders and drags in any order, as no person would ever give them. The numbers are the same in every run.

use super::*;
use crate::draw::Painter;
use crate::testing::{comes_back, picture, plain};
use openctrl_core::editor::{
    Across, Amount, Behind, BubbleForm, Cover, Crop, Effect, EffectSetting, Form, Layer, LineUp,
    OwnStyle, Ratio, Shift, Symbol, Turn,
};
use std::collections::HashSet;

struct Dice {
    now: u64,
    /// Nothing that changes the size of the picture.
    keeps_size: bool,
}

impl Dice {
    fn next(&mut self, count: usize) -> usize {
        self.now ^= self.now << 13;
        self.now ^= self.now >> 7;
        self.now ^= self.now << 17;
        (self.now % count as u64) as usize
    }

    fn one<T: Clone>(&mut self, of: &[T]) -> T {
        of[self.next(of.len())].clone()
    }

    /// Mostly something sensible, and sometimes not.
    fn number(&mut self, up_to: f32) -> f32 {
        match self.next(30) {
            0 => f32::NAN,
            1 => -1e12,
            2 => f32::INFINITY,
            3 => 0.0,
            _ => up_to * (self.next(1200) as f32 / 1000.0 - 0.1),
        }
    }

    fn point(&mut self) -> Point {
        point(self.number(300.0), self.number(200.0))
    }

    fn side(&mut self) -> Side {
        self.one(&[Side::Left, Side::Right, Side::Above, Side::Below])
    }

    fn amount(&mut self) -> Amount {
        let much = self.number(4.0) - 2.0;
        self.one(&[Amount::Steps(much), Amount::To(much * 40.0)])
    }

    fn color(&mut self) -> Color {
        self.one(&[Color::RED, Color::BLUE, Color::WHITE, Color::GREEN])
    }

    fn name(&mut self) -> String {
        self.one(&["Save", "save butt", "Price", "Invoice", "Hi", ""])
            .into()
    }

    fn tool(&mut self) -> Tool {
        let tool = self.one(&Tool::ALL);
        if self.keeps_size && matches!(tool, Tool::Crop | Tool::CutOut) {
            return Tool::Arrow;
        }
        tool
    }

    fn which(&mut self) -> Which {
        match self.next(9) {
            0..4 => Which::Chosen,
            4 => Which::Numbers(vec![self.next(5), self.next(5)]),
            5 => Which::Tool(
                self.tool(),
                self.one(&[Nth::Only, Nth::Last, Nth::Number(2)]),
            ),
            6 => Which::Saying(self.name()),
            7 => Which::AllOfColor(self.color()),
            _ => Which::All,
        }
    }

    fn at(&mut self) -> At {
        let deep = |dice: &mut Dice| Box::new(dice.at());
        match self.next(15) {
            0 | 1 => At::Free,
            2..5 => At::Named(self.name()),
            5 => At::Point(self.point()),
            6 => {
                let (from, to) = (self.point(), self.point());
                At::Area(area(from.x, from.y, to.x, to.y))
            }
            7 => At::Stroke((0..self.next(6)).map(|_| self.point()).collect()),
            8 => At::Mark(self.which()),
            9 => At::Beside(deep(self), self.side()),
            10 => At::Between(deep(self), deep(self)),
            11 => At::FromTo(deep(self), deep(self)),
            12 => At::Beyond(deep(self), self.side()),
            13 => self.one(&[
                At::Everything,
                At::Private,
                At::Spot(Spot::Left),
                At::Half(Side::Above),
            ]),
            _ => At::Each((0..self.next(4)).map(|_| self.at()).collect()),
        }
    }

    fn setting(&mut self) -> Setting {
        let by = self.amount();
        let on = self.next(2) == 0;
        match self.next(20) {
            0 => Setting::Color(self.color()),
            1 => Setting::Inside(on.then(|| self.color())),
            2 => Setting::Width(by),
            3 => Setting::EdgeWidth(by),
            4 => Setting::Size(by),
            5 => Setting::Curved(on),
            6 => Setting::Form(self.one(&[Form::Circle, Form::Star, Form::Box])),
            7 => Setting::Bubble(self.one(&BubbleForm::ALL)),
            8 => Setting::GrowsWithWords(on),
            9 => Setting::Symbol(self.one(&[Symbol::Heart, Symbol::Own("mine".into())])),
            10 => Setting::Words(self.name()),
            11 => Setting::Number(self.one(&[0, 1, 7, u32::MAX])),
            12 => Setting::Bigger(by),
            13 => Setting::Cover(self.one(&[Cover::Blur, Cover::Squares, Cover::BlackOut])),
            14 => Setting::Strength(by),
            15 => Setting::SeeThrough(by),
            16 => Setting::LineSpace(by),
            17 => Setting::Bold(on),
            18 => Setting::EndSize(by),
            _ => Setting::Lighter(self.number(3.0)),
        }
    }

    fn settings(&mut self) -> Vec<Setting> {
        (0..self.next(3)).map(|_| self.setting()).collect()
    }

    fn shift(&mut self) -> Shift {
        match self.next(3) {
            0 => Shift::Steps(self.side(), self.number(4.0)),
            1 => Shift::By(self.number(90.0), self.number(90.0)),
            _ => Shift::To(self.at()),
        }
    }

    fn order(&mut self) -> Order {
        match self.next(36) {
            0..9 => Order::Put {
                tool: self.tool(),
                settings: self.settings(),
                at: self.at(),
            },
            9..12 => Order::Set {
                which: self.which(),
                settings: self.settings(),
            },
            12 | 13 => Order::Move(self.which(), self.shift()),
            14 => Order::Resize(self.which(), self.amount()),
            15 => Order::Rotate(self.which(), self.number(400.0)),
            16 => Order::Delete(self.which()),
            17 => Order::Repeat(self.which()),
            18 => Order::Layer(self.which(), self.one(&[Layer::Front, Layer::Backward])),
            19 => {
                let how = [
                    LineUp::Left,
                    LineUp::Middle,
                    LineUp::GapsAcross,
                    LineUp::GapsDown,
                ];
                Order::LineUp(self.which(), self.one(&how))
            }
            20 => Order::Group(self.which(), self.next(3) > 0),
            21 => Order::Fix(self.which(), self.next(3) == 0),
            22 => Order::Choose(self.which()),
            _ => self.order_for_the_picture(),
        }
    }

    fn order_for_the_picture(&mut self) -> Order {
        let behind = self.one(&[Behind::Empty, Behind::FilledIn]);
        let what = self.next(18);
        if self.keeps_size && matches!(what, 5..9 | 13 | 14) {
            return Order::LetGo;
        }
        match what {
            0 => Order::Area(self.one(&[Form::Circle, Form::Box]), self.at()),
            1 => Order::Corners((0..self.next(6)).map(|_| self.point()).collect()),
            2 => Order::SameColor(Err(self.at()), self.settings()),
            3 => Order::TakeOut(behind),
            4 => Order::Lift(behind),
            5 => Order::Crop(Crop::To(self.at())),
            6 => Order::Crop(Crop::Off(self.at())),
            7 => Order::Crop(Crop::Ratio(Ratio(self.next(5) as u32, self.next(5) as u32))),
            8 => Order::CutOut {
                at: self.at(),
                across: self.one(&[Across::LeftToRight, Across::TopToBottom]),
                edge: None,
                gap: self.number(20.0),
            },
            9 => Order::Fill(self.color(), self.at(), self.settings()),
            10 => Order::Erase(self.at(), self.settings()),
            11 => {
                let settings = vec![
                    EffectSetting::Size(self.amount()),
                    EffectSetting::At(self.at()),
                ];
                Order::Effect(self.one(&Effect::ALL), settings)
            }
            12 => Order::TakeOff(self.one(&Effect::ALL)),
            13 => Order::PicturePercent(self.number(200.0)),
            14 => Order::TurnPicture(match self.next(4) {
                0 => Turn::Right,
                1 => Turn::MirrorAcross,
                2 => Turn::MirrorDown,
                _ => Turn::Degrees(self.number(90.0)),
            }),
            15 => self.one(&[
                Order::Undo(2),
                Order::Redo(1),
                Order::Original,
                Order::LetGo,
            ]),
            16 => Order::KeepStyle(self.name()),
            _ => Order::Style(OwnStyle::Use(self.name())),
        }
    }

    fn mouse(&mut self, editor: &mut Editor) {
        if self.next(3) == 0 {
            does(editor, Order::Take(self.tool()));
        }
        editor.choose_area_by(self.one(&[AreaBy::Form, AreaBy::Corners, AreaBy::Hand]));
        let grips: Vec<Point> = editor
            .frames()
            .iter()
            .flat_map(|it| it.grips.clone())
            .map(|it| it.1)
            .collect();
        let from = if grips.is_empty() || self.next(2) == 0 {
            self.point()
        } else {
            self.one(&grips)
        };
        editor.press(from, 6.0, self.next(4) == 0);
        for _ in 0..self.next(5) {
            editor.drag(self.point(), self.next(3) == 0);
            sound(editor, self.keeps_size);
        }
        editor.release();
    }
}

/// What holds whatever was done. A mark may be cut off by cropping, but never lie where nobody can see it.
#[track_caller]
fn sound(editor: &Editor, has_its_size: bool) {
    let mut ids = HashSet::new();
    let picture = editor.picture();
    for number in 1..=count(editor) {
        let (mark, area) = (mark(editor, number), bounds(editor, number));
        assert!(ids.insert(mark.id), "the same number twice");
        let is_finite = [area.x, area.y, area.width, area.height]
            .iter()
            .all(|it| it.is_finite());
        assert!(is_finite && mark.turned.is_finite(), "{mark:?}");
        assert!(area.width >= 0.0 && area.height >= 0.0, "{mark:?}");
        assert!(
            !has_its_size || is_inside(editor, &area),
            "{area:?} {picture:?} {mark:?}"
        );
        let style = &mark.style;
        if matches!(mark.kind, Kind::Hide(_)) {
            assert!(style.see_through == 0.0 && mark.turned == 0.0, "{mark:?}");
        }
        let sizes = [
            style.size,
            style.width,
            style.bigger,
            style.line_space,
            style.strength,
        ];
        assert!(
            sizes.iter().all(|it| it.is_finite() && *it > 0.0),
            "{style:?}"
        );
    }
    assert!(editor.chosen().iter().all(|id| ids.contains(id)));
    editor.list();
    editor.hit(picture.center(), 4.0);
}

#[test]
fn nothing_breaks_and_everything_can_be_taken_back() {
    for seed in 1..=400_u64 {
        let mut dice = Dice {
            now: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15),
            keeps_size: seed % 2 == 0,
        };
        let scale = dice.one(&SCALES);
        let things = vec![
            thing("Save", ThingKind::Control, area(20.0, 20.0, 60.0, 20.0)),
            thing("Save", ThingKind::Control, area(180.0, 120.0, 60.0, 20.0)),
            thing("Price 20", ThingKind::Text, area(100.0, 60.0, 50.0, 14.0)),
            thing("", ThingKind::Image, area(0.0, 100.0, 90.0, 80.0)),
        ];
        let mut editor = Editor::new(sheet(300, 200, scale, things), letters());
        let first = editor.sheet().clone();
        for _ in 0..50 {
            if dice.next(4) == 0 {
                dice.mouse(&mut editor);
            } else {
                let order = dice.order();
                // Shown only if the test fails.
                println!("{order:?}");
                let before = editor.now.clone();
                let done = editor.carry_out(&order);
                if let Done::Not(words) = &done {
                    assert!(editor.now.looks_like(&before.sheet), "{order:?}");
                    assert!(words.ends_with(['.', '?']), "{words}");
                }
                if !editor.waiting().is_empty() && dice.next(3) > 0 {
                    editor.answer(1 + dice.next(editor.waiting().len()));
                }
            }
            sound(&editor, dice.keeps_size);
        }
        editor.give_up_question();
        comes_back(editor.sheet());
        let last = editor.now.clone();
        let changed = !last.looks_like(&first);
        if matches!(editor.carry_out(&Order::Undo(usize::MAX)), Done::Changed(_)) {
            assert!(editor.now.looks_like(&first), "{seed}");
            let again = editor.carry_out(&Order::Redo(usize::MAX));
            assert!(matches!(again, Done::Changed(_)));
        } else {
            assert!(!changed);
        }
    }
}

/// Something lies in the picture itself, something in another one beside it, and there is a text. All of them have a color that
/// nothing else has, and all of them are covered. Whatever is done then, either the editor says that it shows more, or nobody can
/// find that color in the finished picture.
#[test]
fn whatever_an_ai_orders_nobody_sees_what_was_hidden() {
    const SECRET: Color = Color(255, 0, 255);
    let secret = [area(30.0, 30.0, 40.0, 16.0), area(150.0, 90.0, 20.0, 30.0)];
    let ground = picture(200, 150, |x, y| {
        let at = point(x as f32 + 0.5, y as f32 + 0.5);
        match secret.iter().any(|area| area.has(at)) {
            true => SECRET,
            false => Color(210, 214, 220),
        }
    });
    let hide = |area: Area| put(Tool::Hide, At::Area(area));
    let (mut more, mut done) = (0, 0);
    for seed in 1..=150_u64 {
        let mut dice = Dice {
            now: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15),
            keeps_size: false,
        };
        let scale = dice.one(&SCALES);
        let things = vec![
            thing("Save", ThingKind::Control, area(20.0, 60.0, 60.0, 20.0)),
            thing("Price 20", ThingKind::Text, secret[0]),
        ];
        let first = Sheet {
            ground: Arc::new(ground.clone()),
            ..sheet(200, 150, scale, things)
        };
        let mut editor = Editor::new(first, letters());
        for area in secret {
            does(&mut editor, hide(area));
        }
        let text = vec![
            Setting::Words("IIIII".into()),
            Setting::Color(SECRET),
            Setting::Bold(true),
        ];
        let place = At::Area(area(90.0, 20.0, 80.0, 30.0));
        does(&mut editor, put_with(Tool::Text, place, text));
        let text = bounds(&editor, 3).grown(5.0);
        does(&mut editor, hide(text));
        editor.add_picture(plain_one(plain(40, 30, SECRET), scale));
        let other = bounds(&editor, 5);
        does(&mut editor, hide(other));
        for _ in 0..25 {
            editor.watch_covers();
            let order = dice.order();
            // The first can bring back the moment between adding a picture and covering it, which is for the person alone. The other
            // gives the color of the hidden text to marks that hide nothing.
            if matches!(order, Order::Redo(_) | Order::KeepStyle(_)) {
                continue;
            }
            let before = editor.now.clone();
            editor.carry_out(&order);
            editor.give_up_question();
            if editor.covers_less() {
                more += 1;
                editor.as_it_was_watched();
                assert!(editor.now.looks_like(&before.sheet), "{order:?}");
                continue;
            }
            done += usize::from(!editor.now.looks_like(&before.sheet));
            let seen = Painter::new(letters()).draw(editor.sheet(), 1.0);
            let mut pixels = seen.pixels().iter();
            let is_seen = pixels.any(|it| it.red() > 200 && it.green() < 60 && it.blue() > 200);
            assert!(!is_seen, "{seed}: {order:?}");
        }
    }
    assert!(
        more > 100 && done > 500,
        "{more} showed more, {done} did not"
    );
}
