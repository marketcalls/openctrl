//! Carries out orders, whoever gives them.

use crate::photo::PhotoWindow;
use crate::photo::color::Ink;
use crate::photo::mouse::Mouse;
use crate::photo::ready::STRIPS;
use crate::photo::rows::{Part, Press, Words, begins_with};
use crate::photo::work::is_the_same;
use futures::channel::oneshot;
use gpui::{App, AppContext, Context, Task, Window};
use openctrl_core::editor::{
    Amount, Area, At, Crop, Effect, EffectSetting, Order, OwnStyle, Point, Ratio, Setting, Shift,
    Tool, Use, Which,
};
use openctrl_picture::{Done, MarkId, Pixmap, Sheet};
use std::sync::Arc;

const NO_WORDS: &str = "There are no words here that I can read. Choose another part, or nothing for the whole picture.";

/// What one press of plus or minus does to the zoom.
const ZOOM_STEP: f32 = 1.25;

/// A slider that is pulled, words that are typed and a key that is held give many orders. For the person they are one change, so
/// each takes back the one before, and one undo takes back all of them.
#[derive(Debug)]
pub struct Series {
    about: &'static str,
    /// The last order changed the picture, so there is something to take back.
    changed: bool,
    chosen: Vec<MarkId>,
    moved: (f32, f32),
}

impl PhotoWindow {
    /// One order of the mouse or the keyboard. Only what went wrong needs words, because the rest can be seen.
    pub fn give(&mut self, order: Order, window: &mut Window, cx: &mut Context<Self>) {
        self.series = None;
        self.missing = None;
        self.waiting.clear();
        let done = self.carry_out(&order, window, cx);
        self.ask_if_needed(&done, cx);
        self.tell_what_is_not_seen(&done);
    }

    /// Why nothing happened, or what one should know about it. The rest can be seen.
    pub fn tell_what_is_not_seen(&self, done: &Done) {
        let words = match done {
            Done::Not(why) => Some(why.as_str()),
            done => done.warning(),
        };
        if let Some(words) = words.filter(|words| !words.is_empty()) {
            self.host.tell(words);
        }
    }

    /// The next step of a series. `about` keeps two of them apart.
    pub fn steer(
        &mut self,
        about: &'static str,
        order: Order,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let same = self.series.take().filter(|series| series.about == about);
        let mut series = same.unwrap_or_else(|| Series {
            about,
            changed: false,
            chosen: self.work.chosen().to_vec(),
            moved: (0.0, 0.0),
        });
        if series.changed {
            self.work.carry_out(&Order::Undo(1));
            self.choose_again(&series.chosen);
        }
        let order = match order {
            // So far together.
            Order::Move(which, Shift::By(x, y)) => {
                series.moved = (series.moved.0 + x, series.moved.1 + y);
                Order::Move(which, Shift::By(series.moved.0, series.moved.1))
            }
            order => order,
        };
        let before = self.work.sheet().clone();
        let done = self.carry_out(&order, window, cx);
        series.changed = !is_the_same(&before, self.work.sheet());
        series.chosen = self.work.chosen().to_vec();
        self.series = Some(series);
        self.tell_what_is_not_seen(&done);
    }

    /// Taking something back may have let go of the marks.
    fn choose_again(&mut self, chosen: &[MarkId]) {
        if self.work.chosen() == chosen {
            return;
        }
        let marks = self.work.sheet().marks.iter().enumerate();
        let numbers: Vec<usize> = marks
            .filter(|(_, mark)| chosen.contains(&mark.id))
            .map(|(place, _)| place + 1)
            .collect();
        if !numbers.is_empty() {
            self.work.carry_out(&Order::Choose(Which::Numbers(numbers)));
        }
    }

    pub fn carry_out(
        &mut self,
        order: &Order,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Done {
        self.asked = None;
        let before = self.work.sheet().clone();
        let done = match order {
            Order::Zoom(amount) => self.zoom(*amount, window),
            Order::Grid(on) => {
                self.ways.grid = *on;
                self.work.carry_out(order);
                Done::Changed(format!(
                    "The grid is {}",
                    if *on { "shown" } else { "hidden" }
                ))
            }
            Order::Snap(on) => {
                self.ways.snap = *on;
                self.work.carry_out(order);
                Done::Changed(format!("Snapping is {}", if *on { "on" } else { "off" }))
            }
            Order::Take(tool) => self.take(*tool),
            Order::KeepStyle(name) => self.keep_style(name),
            Order::Style(OwnStyle::Use(name)) => self.use_style(name),
            Order::Style(OwnStyle::Rename(from, to)) => self.rename_style(from, to),
            Order::Style(OwnStyle::Forget(name)) => self.forget_style(name),
            Order::Use(what) => self.use_it(what, window, cx),
            order => self.work.carry_out(order),
        };
        self.after(&before, window, cx);
        done
    }

    /// Orders for the picture itself. They are one step for undo.
    pub fn carry_out_together(
        &mut self,
        orders: &[Order],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Done> {
        self.asked = None;
        let before = self.work.sheet().clone();
        let all = self.work.carry_out_all(orders);
        self.after(&before, window, cx);
        all
    }

    /// Something may have changed since `before`, by an order or with the mouse.
    pub fn after(&mut self, before: &Sheet, window: &mut Window, cx: &mut Context<Self>) {
        if !is_the_same(before, self.work.sheet()) {
            self.was_changed(cx);
        }
        self.typing_goes_on(window, cx);
        self.show_what_is_set(cx);
    }

    fn take(&mut self, tool: Tool) -> Done {
        self.ways.taken(tool);
        if tool == Tool::MyStyles {
            return Done::Changed(tool.name().into()); // whatever is used from there has a tool of its own
        }
        self.work.carry_out(&Order::Take(tool))
    }

    fn zoom(&mut self, amount: Option<Amount>, window: &Window) -> Done {
        let (placed, room) = (self.placed(window), self.room(window));
        match amount {
            None => self.view.show_all(),
            Some(Amount::To(zoom)) => self.view.zoom_in_the_middle(zoom, &placed, &room),
            Some(Amount::Steps(steps)) => {
                let zoom = placed.zoom * ZOOM_STEP.powf(steps);
                self.view.zoom_in_the_middle(zoom, &placed, &room);
            }
        }
        let now = self.placed(window).zoom * 100.0;
        Done::Changed(format!("{}%", now.round()))
    }

    /// Draws it in the size of the file, away from the UI thread, and hands it to the app.
    fn use_it(&mut self, what: &Use, window: &mut Window, cx: &mut Context<Self>) -> Done {
        match what {
            Use::Close => window.remove_window(),
            Use::CopyWords => return self.copy_words(cx),
            _ => self.hand_over(what.clone(), cx),
        }
        Done::ForTheApp(what.clone())
    }

    /// The picture with all its marks, in the size of the file. It waits for the fonts.
    pub fn finished(&self, cx: &App) -> Task<(Sheet, Arc<Pixmap>)> {
        let (sheet, painter) = (self.sheet_to_keep(), self.painter_to_come());
        cx.background_spawn(async move {
            let picture = painter.await.draw(&sheet, 1.0);
            (sheet, Arc::new(picture))
        })
    }

    /// Also if the window closes right after that.
    fn hand_over(&self, what: Use, cx: &mut Context<Self>) {
        let (finished, host) = (self.finished(cx), self.host.clone());
        cx.spawn(async move |this, cx| {
            let (sheet, picture) = finished.await;
            let (answer, answered) = oneshot::channel();
            host.use_it(what.clone(), sheet.clone(), picture, answer);
            match answered.await {
                Ok(Ok(())) if matches!(what, Use::Save(_) | Use::SaveAs(..)) => {
                    let _ = this.update(cx, |this, cx| {
                        // The person may have gone on in the meantime, and that is not saved.
                        if is_the_same(&sheet, this.work.sheet()) {
                            this.was_saved(cx);
                        }
                    });
                }
                Ok(Err(why)) => host.tell(&why),
                // Done, or the app has nothing to say about it.
                Ok(Ok(())) | Err(_) => {}
            }
        })
        .detach();
    }

    fn copy_words(&self, cx: &mut Context<Self>) -> Done {
        let words = self.words();
        if words.is_empty() {
            return Done::Not(NO_WORDS.into());
        }
        let (answer, answered) = oneshot::channel();
        self.host.copy_words(words, answer);
        let host = self.host.clone();
        cx.spawn(async move |_, _| {
            if let Ok(Err(why)) = answered.await {
                host.tell(&why);
            }
        })
        .detach();
        Done::ForTheApp(Use::CopyWords)
    }

    /// Around the chosen part, in pixels of the sheet.
    pub fn chosen_area(&self) -> Option<Area> {
        let points = self.work.chosen_part();
        let first = *points.first()?.first()?;
        let all = points.iter().flatten();
        Some(all.fold(Area::between(first, first), |area, point| {
            area.with(&Area::between(*point, *point))
        }))
    }

    /// What a press in the settings does.
    pub fn press(&mut self, press: Press, window: &mut Window, cx: &mut Context<Self>) {
        match press {
            Press::Order(order) => return self.give(order, window, cx),
            Press::AnyColor(ink) => {
                let other = self.ways.any_color != Some(ink);
                self.ways.any_color = other.then_some(ink);
                self.ways.takes_color = None;
            }
            Press::TakeColor(ink, on) => self.ways.takes_color = on.then_some(ink),
            Press::MoreAboutShadow => {
                self.ways.more_about_shadow = !self.ways.more_about_shadow;
            }
            Press::Finds(on) => self.ways.finds = on,
            Press::Way(way) => {
                self.ways.area = way;
                self.mouse = Mouse::Free;
                if let Some(form) = way.form() {
                    self.set(Setting::Form(form), window, cx);
                }
            }
            Press::Ratio(ratio) => self.crop_to(ratio, window, cx),
            Press::Strip(number) => {
                if let Some((_, across, edge)) = STRIPS.get(number) {
                    (self.ways.across, self.ways.edge) = (*across, *edge);
                }
            }
            Press::Across(across) => self.ways.across = across,
            Press::Gap(gap) => self.ways.gap = gap,
            Press::AllAtOnce(on) => self.simplify_all(on, window, cx),
            Press::AddOwnPicture => self.host.add_own_picture(),
            Press::Open(part) => self.unfold(part),
            Press::OwnWords(on) => self.own_words(on, window, cx),
            Press::WatermarkPicture(on) => {
                self.ways.watermark_picture = on;
                if !on {
                    self.words_of_the_watermark(window, cx);
                }
            }
        }
        self.show_what_is_set(cx);
    }

    pub fn set(&mut self, setting: Setting, window: &mut Window, cx: &mut Context<Self>) {
        let order = Order::Set {
            which: Which::Chosen,
            settings: vec![setting],
        };
        self.give(order, window, cx);
    }

    /// A part of a form cuts at once. Without one the mouse says what stays.
    fn crop_to(&mut self, ratio: Option<Ratio>, window: &mut Window, cx: &mut Context<Self>) {
        self.ways.ratio = ratio;
        if let Some(ratio) = ratio {
            self.give(Order::Crop(Crop::Ratio(ratio)), window, cx);
        }
    }

    fn simplify_all(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        if on {
            let order = Order::Put {
                tool: Tool::Simplify,
                settings: Vec::new(),
                at: At::Everything,
            };
            let before = self.marks();
            self.give(order, window, cx);
            let new = self.marks().into_iter().find(|mark| !before.contains(mark));
            self.ways.all_at_once = new;
        } else if let Some(all) = self.ways.all_at_once.take() {
            let place = self.marks().iter().position(|mark| *mark == all);
            if let Some(place) = place {
                let all = Which::Numbers(vec![place + 1]);
                self.give(Order::Delete(all), window, cx);
            }
        }
    }

    /// Each by what stays the same while its number changes.
    pub fn marks(&self) -> Vec<MarkId> {
        let marks = self.work.sheet().marks.iter();
        marks.map(|mark| mark.id).collect()
    }

    fn unfold(&mut self, part: Part) {
        let other = self.ways.open != Some(part);
        self.ways.open = other.then_some(part);
        (self.ways.any_color, self.ways.takes_color) = (None, None);
    }

    /// The switch beside the name of an effect.
    pub fn switch_effect(
        &mut self,
        effect: Effect,
        on: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if on {
            self.ways.open = Some(Part::Effect(effect));
            let mut settings = begins_with(effect);
            if effect == Effect::Watermark {
                let words = self.fields.words(Words::Watermark, cx);
                settings.push(EffectSetting::Words(words));
            }
            self.give(Order::Effect(effect, settings), window, cx);
        } else {
            self.give(Order::TakeOff(effect), window, cx);
        }
    }

    fn own_words(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.ways.own_words = on;
        let words = match on {
            true => self.fields.words(Words::Caption, cx),
            false => String::new(),
        };
        let caption = self.work.sheet().whole.caption.as_ref();
        if caption.map_or("", |caption| caption.words.as_str()) != words {
            let words = vec![EffectSetting::Words(words)];
            self.give(Order::Effect(Effect::Caption, words), window, cx);
        }
    }

    fn words_of_the_watermark(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.work.sheet().whole.watermark.is_some() {
            let words = vec![EffectSetting::Words(
                self.fields.words(Words::Watermark, cx),
            )];
            self.give(Order::Effect(Effect::Watermark, words), window, cx);
        }
    }

    /// The person clicked on the picture while a color waits for one.
    pub fn take_color(&mut self, ink: Ink, at: Point, window: &mut Window, cx: &mut Context<Self>) {
        self.ways.takes_color = None;
        let color = self.work.color_at(at);
        if let Some(order) = ink.order(color) {
            self.give(order, window, cx);
        }
        cx.notify();
    }
}
