//! Every order comes through here, whoever gives it: a button, a key, a sentence or an AI. So all of them do the same, and what cannot be
//! done is refused in one place.

use super::{AT_REST, Files, FilmWindow};
use crate::editors::State;
use crate::film::rows::{Now, Press};
use crate::film::tools::Tool;
use futures::channel::oneshot;
use gpui::{Context, Window};
use openctrl_core::film::{By, Format, Kind, Millis, Moment, Order, Part, Size, Use};
use openctrl_picture::film::{Cutter, Done, NotDone, Watch};

/// Nothing is made or changed by these, so a video that a newer openctrl changed can have them, too.
fn only_watches(order: &Order) -> bool {
    matches!(
        order,
        Order::Play
            | Order::Pause
            | Order::GoTo(_)
            | Order::Listen(_)
            | Order::Speed(_)
            | Order::Choose(..)
            | Order::LetGo
            | Order::Zoom(_)
            | Order::Use(Use::Close)
    )
}

impl FilmWindow {
    /// Carries out what the person said or an AI answered, all of it or nothing. `here` is that of the [`seen`](FilmWindow::seen) with
    /// which the words were understood. What comes back is for the line of the bar. Only a "close it" ends the window.
    pub fn hear(
        &mut self,
        orders: &[Order],
        here: Millis,
        by: By,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Vec<Done>, NotDone> {
        self.settle(cx);
        let done = self.apply(orders, here, by, cx)?;
        // The settings show what came of it.
        if let Some(tool) = orders.iter().rev().find_map(Tool::of) {
            self.tool = tool;
        }
        if let Some(Order::Use(Use::Save(format, size) | Use::SaveAs(_, format, size))) =
            orders.last()
            && (self.ways.format, self.ways.size) != (*format, *size)
        {
            (self.ways.format, self.ways.size) = (*format, *size);
            self.asks_how_large(cx);
        }
        self.hands_on(&done, window, cx);
        Ok(done)
    }

    /// An order of the mouse or the keyboard. Only what went wrong needs words, because the rest can be seen.
    pub(super) fn give(&mut self, orders: &[Order], window: &mut Window, cx: &mut Context<Self>) {
        self.settle(cx);
        match self.apply(orders, self.here(), By::Person, cx) {
            Ok(done) => {
                for done in &done {
                    if let Done::Not(why) = done {
                        self.host.tell(why);
                    }
                }
                self.hands_on(&done, window, cx);
            }
            Err(why) => self.host.tell(&why.to_string()),
        }
    }

    /// Changes the video and plays it. What leaves the window is up to [`hands_on`](FilmWindow::hands_on).
    pub(super) fn apply(
        &mut self,
        orders: &[Order],
        here: Millis,
        by: By,
        cx: &mut Context<Self>,
    ) -> Result<Vec<Done>, NotDone> {
        if let Some(why) = self.unclear()
            && let Some(index) = orders.iter().position(|it| !only_watches(it))
        {
            return Err(NotDone {
                index,
                order: None,
                why,
            });
        }
        let done = self.cutter.carry_out_all(orders, here, by)?;
        self.began = None;
        if !self.cutter.is_kept() {
            self.changed(cx);
        }
        for done in &done {
            if let Done::Watch(watch) = done {
                self.watch(*watch);
            }
        }
        self.look(cx);
        self.looks(cx);
        cx.notify();
        Ok(done)
    }

    /// What the app does with the finished video.
    fn hands_on(&mut self, done: &[Done], window: &mut Window, cx: &mut Context<Self>) {
        for done in done {
            match done {
                Done::Picture(at) => self.host.as_picture(*at, self.answered(cx)),
                Done::ForTheApp(Use::Close) => window.remove_window(),
                Done::ForTheApp(what) => self.host.use_it(what.clone(), self.answered(cx)),
                Done::Changed(_) | Done::Not(_) | Done::Watch(_) => {}
            }
        }
    }

    /// Written down before anything is made of it.
    fn changed(&mut self, cx: &mut Context<Self>) {
        let (changes, steps) = (self.cutter.changes(), self.cutter.steps());
        self.host.keep(changes.clone(), steps);
        if let Some(files) = &mut self.files {
            files.player.change(changes);
        }
        self.cutter.keep();
        self.state = State::changed(self.host.now(), cx);
        self.asks_how_large(cx);
    }

    fn watch(&mut self, watch: Watch) {
        let Some(Files { player, .. }) = &mut self.files else {
            return;
        };
        match watch {
            Watch::Play => player.play(),
            Watch::Pause => player.pause(),
            Watch::GoTo(time) => player.go_to(time),
            Watch::Listen(part) => player.listen(part),
            Watch::Speed(speed) => match player.set_speed(speed) {
                Ok(()) => self.speed = speed,
                Err(why) => self.host.tell(&why),
            },
            // The timeline shows it, and comes to where it is.
            Watch::Chosen(part) => self.shows_in_timeline(part.from),
            Watch::LetGo => self.ways.hidden = None,
            Watch::Zoom(steps) => self.goes_closer(steps),
        }
    }

    /// Why nothing but playing works, in words for the person. A newer openctrl changed something that this one does not know.
    pub(super) fn unclear(&self) -> Option<String> {
        let understood = self.cutter.changes().understood(&self.recorded);
        understood.err().map(|why| format!("{why}."))
    }

    pub(super) fn is_only_sound(&self) -> bool {
        self.recorded.kind == Kind::Sound
    }

    /// What the settings have to know. `cutter` is the one of the video, or the copy on which something is tried out.
    pub(super) fn now_of<'a>(&'a self, cutter: &'a Cutter) -> Now<'a> {
        let all = &cutter.changes().hidden;
        let is_there = |id: &u64| all.iter().any(|it| it.id == *id);
        // While somebody pulls at it, the copy has it at the end of the list, with another id.
        let hidden = self.ways.hidden.and_then(|id| match is_there(&id) {
            true => Some(id),
            false => all.last().filter(|_| self.trial.is_some()).map(|it| it.id),
        });
        Now {
            recorded: &self.recorded,
            changes: cutter.changes(),
            chosen: cutter.chosen(),
            hidden,
            here: self.here(),
            ways: &self.ways,
            large: self.large.as_deref(),
        }
    }

    pub(super) fn take(&mut self, tool: Tool, window: &mut Window, cx: &mut Context<Self>) {
        self.settle(cx);
        self.tool = tool;
        if tool == Tool::Gif {
            return self.press(Press::As(Format::Gif), window, cx);
        }
        cx.notify();
    }

    /// One press in the settings.
    pub(super) fn press(&mut self, press: Press, window: &mut Window, cx: &mut Context<Self>) {
        match press {
            Press::Orders(orders) => self.give(&orders, window, cx),
            Press::Step { back } => self.steps(back, cx),
            Press::Pull(pull) => {
                self.pulls(&pull, cx);
                self.settle(cx);
            }
            Press::As(format) => {
                if self.ways.format != format {
                    // The sizes are those of a moving GIF.
                    self.ways.size = Size::Usual;
                }
                self.ways.format = format;
                self.asks_how_large(cx);
            }
            Press::Size(size) => {
                self.ways.size = size;
                self.asks_how_large(cx);
            }
            Press::Hidden(id) => {
                let is_it = self.ways.hidden == Some(id);
                self.ways.hidden = (!is_it).then_some(id);
                let during = self.cutter.changes().hidden.iter().find(|it| it.id == id);
                // So that one sees what this row means.
                if let Some(during) = during.map(|it| it.during)
                    && !is_it
                    && !during.has(self.here())
                {
                    self.shows_moment(during.from, cx);
                    self.looks(cx);
                }
            }
        }
        cx.notify();
    }

    /// To the next picture, or to the one before.
    pub(super) fn steps(&mut self, back: bool, cx: &mut Context<Self>) {
        self.settle(cx);
        if let Some(Files { player, .. }) = &mut self.files {
            match back {
                true => player.step_back(),
                false => player.step_on(),
            }
        }
        self.look(cx);
        self.looks(cx);
        let here = self.here();
        self.shows_in_timeline(here);
        cx.notify();
    }

    /// With one of both ends here. Without a part there is a new one, up to the end or from the beginning.
    pub(super) fn sets_end(&mut self, is_start: bool, window: &mut Window, cx: &mut Context<Self>) {
        let here = self.here();
        let whole = Part::between(Millis(0), self.recorded.length);
        let part = self.cutter.chosen().unwrap_or(whole);
        let part = match is_start {
            true if here < part.to => Part { from: here, ..part },
            true => Part {
                from: here,
                ..whole
            },
            false if here > part.from => Part { to: here, ..part },
            false => Part { to: here, ..whole },
        };
        let order = Order::Choose(Moment::At(part.from), Moment::At(part.to));
        self.give(&[order], window, cx);
    }

    /// For the settings of "Save". Whoever answers needs the changes, and those were kept before.
    pub(super) fn asks_how_large(&mut self, cx: &mut Context<Self>) {
        (self.large, self.asks_size) = (None, None);
        if self.unclear().is_some() {
            return;
        }
        let (format, size) = (self.ways.format, self.ways.size);
        self.asks_size = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(AT_REST).await;
            let (answer, comes) = oneshot::channel();
            let _ = this.update(cx, |this, _| this.host.how_large(format, size, answer));
            if let Ok(large) = comes.await {
                let _ = this.update(cx, |this, cx| {
                    this.large = Some(large);
                    cx.notify();
                });
            }
        }));
    }
}
