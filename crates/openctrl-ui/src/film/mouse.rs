//! The mouse: in the timeline, on the sliders, and on the picture. Whatever it pulls is tried out first, see `pull.rs`.

use crate::editors::{Line, main_key};
use crate::film::FilmWindow;
use crate::film::rows::{End, Press, Pull, Pulled, SHORTEST, Slide, pulled_part};
use crate::film::timeline::{NEAR, Scope};
use crate::film::tools::Tool;
use gpui::{
    Context, MouseDownEvent, MouseMoveEvent, PinchEvent, Pixels, ScrollDelta, ScrollEvent, Window,
};
use openctrl_core::editor::{Area, At, Point};
use openctrl_core::film::{Millis, Moment, Order, Part, Stretch};

/// For one line of the wheel, and for one point of a trackpad.
const BY_LINE: f32 = 1.2;
const BY_POINT: f32 = 1.01;
/// A hand trembles. Below this it is a click, in points.
const A_DRAG: f32 = 3.0;

/// What it pulls at the moment.
#[derive(Default)]
pub enum Mouse {
    #[default]
    Free,
    /// The line for now. `from` is where it went down, as long as it has not moved.
    Line {
        from: Option<f32>,
        played: bool,
    },
    /// One end of a part, with a little between the mouse and that end. `line` is where the line for now was before.
    End {
        pull: Pull,
        beside: f32,
        line: Millis,
    },
    /// A new part, from here on.
    Part {
        from: Millis,
        line: Millis,
    },
    /// An area that is to be hidden, in pixels of the recording.
    Box {
        from: Point,
        to: Point,
    },
    Slide {
        slide: Slide,
        line: Line,
    },
}

impl FilmWindow {
    /// Which part the two handles in the timeline belong to. There is never more than one, or nobody knew which one they pull.
    pub(super) fn held(&self) -> Option<(Pulled, Part)> {
        if self.unclear().is_some() {
            return None;
        }
        let what = match (self.tool, self.ways.hidden) {
            (Tool::Trim, _) => Pulled::Stays,
            (Tool::Hide, Some(_)) => Pulled::Hidden,
            _ => Pulled::Chosen,
        };
        let part = pulled_part(what, &self.now_of(self.shown()))?;
        Some((what, part))
    }

    /// The handle below the mouse.
    pub(super) fn handle_at(&self, x: f32, scope: &Scope) -> Option<(Pull, f32)> {
        let (what, part) = self.held()?;
        let ends = [(End::From, part.from), (End::To, part.to)];
        let ends = ends.map(|(end, to)| (end, to, x - scope.x(to)));
        let near = ends.into_iter().filter(|(.., beside)| beside.abs() <= NEAR);
        // Where both are, the one on this side.
        let (end, to, beside) = near.min_by(|one, other| {
            let away = |(end, _, beside): &(End, Millis, f32)| match end {
                End::From => beside.abs() + if *beside > 0.0 { 0.1 } else { 0.0 },
                End::To => beside.abs() + if *beside < 0.0 { 0.1 } else { 0.0 },
            };
            away(one).total_cmp(&away(other))
        })?;
        let pull = Pull {
            what,
            part,
            end,
            to,
        };
        Some((pull, beside))
    }

    pub(super) fn timeline_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        self.settle(cx);
        let tracks = self.tracks(window);
        let scope = self.scope(&tracks);
        let x = f32::from(event.position.x) - tracks.left;
        let can_change = self.unclear().is_none();
        if event.modifiers.shift && can_change {
            let line = self.here();
            let from = self.snapped(scope.time(x), Pulled::Chosen, line, &scope);
            self.mouse = Mouse::Part { from, line };
            return;
        }
        if let Some((pull, beside)) = self.handle_at(x, &scope) {
            let line = self.here();
            self.mouse = Mouse::End { pull, beside, line };
            return;
        }
        let played = self.plays();
        self.mouse = Mouse::Line {
            from: Some(x),
            played,
        };
        self.shows_moment(scope.time(x), cx);
    }

    /// On the picture. Only who takes the tool for it draws there.
    pub(super) fn desk_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        let place = self.place(window);
        let (x, y) = on_desk(event.position);
        if !self.draws_boxes() || !place.has(x, y) {
            return;
        }
        self.settle(cx);
        // Nobody can draw around something that moves.
        if let Some(files) = &mut self.files {
            files.player.pause();
        }
        let at = place.in_recording(x, y);
        self.mouse = Mouse::Box { from: at, to: at };
        self.look(cx);
        cx.notify();
    }

    /// Whether a box on the picture hides what is in it.
    pub(super) fn draws_boxes(&self) -> bool {
        self.tool == Tool::Hide && !self.is_only_sound() && self.unclear().is_none()
    }

    pub(super) fn slide_down(
        &mut self,
        slide: Slide,
        line: Line,
        at: Pixels,
        cx: &mut Context<Self>,
    ) {
        self.settle(cx);
        let value = slide.at(line.along(at));
        self.slides_to(&slide, value, cx);
        self.mouse = Mouse::Slide { slide, line };
    }

    fn slides_to(&mut self, slide: &Slide, value: f32, cx: &mut Context<Self>) {
        match (slide.gives)(value) {
            Press::Orders(orders) => self.tries(orders, cx),
            Press::Pull(pull) => self.pulls(&pull, cx),
            _ => {} // no slider gives anything else
        }
    }

    /// The same with the arrow keys.
    pub(super) fn slides_by_keys(&mut self, slide: &Slide, value: f32, cx: &mut Context<Self>) {
        self.slides_to(slide, value, cx);
        self.settles_soon(cx);
    }

    pub(super) fn mouse_moved(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.mouse, Mouse::Free) {
            return;
        }
        // It was let go outside of the window, where nobody heard of it.
        if event.pressed_button.is_none() {
            return self.mouse_up(window, cx);
        }
        let tracks = self.tracks(window);
        let x = f32::from(event.position.x) - tracks.left;
        match std::mem::take(&mut self.mouse) {
            Mouse::Free => {}
            Mouse::Line { from, played } => {
                let from = from.filter(|from| (x - from).abs() < A_DRAG);
                self.mouse = Mouse::Line { from, played };
                if from.is_none() {
                    if let Some(files) = &mut self.files {
                        files.player.pause();
                    }
                    let time = self.scope_at(x, &tracks).time(x);
                    self.shows_moment(time, cx);
                }
            }
            Mouse::End {
                mut pull,
                beside,
                line,
            } => {
                let scope = self.scope_at(x, &tracks);
                let time = scope.time(x - beside);
                pull.to = self.snapped(time, pull.what, line, &scope);
                self.pulls(&pull, cx);
                self.mouse = Mouse::End { pull, beside, line };
            }
            Mouse::Part { from, line } => {
                let scope = self.scope_at(x, &tracks);
                let to = self.snapped(scope.time(x), Pulled::Chosen, line, &scope);
                let part = Part::between(from, to);
                if part.length() >= SHORTEST {
                    self.tries(vec![Order::Choose(Moment::At(from), Moment::At(to))], cx);
                    self.shows_moment(to, cx);
                }
                self.mouse = Mouse::Part { from, line };
            }
            Mouse::Box { from, .. } => {
                let (x, y) = on_desk(event.position);
                let to = self.place(window).in_recording(x, y);
                self.mouse = Mouse::Box { from, to };
                cx.notify();
            }
            Mouse::Slide { slide, line } => {
                let value = slide.at(line.along(event.position.x));
                self.slides_to(&slide, value, cx);
                self.mouse = Mouse::Slide { slide, line };
            }
        }
    }

    pub(super) fn mouse_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match std::mem::take(&mut self.mouse) {
            Mouse::Free => return,
            Mouse::Line { from, played } => {
                match from {
                    Some(x) => self.clicked_at(x, window, cx),
                    None if played => {
                        if let Some(files) = &mut self.files {
                            files.player.play();
                        }
                        self.look(cx);
                    }
                    None => {}
                }
                self.looks(cx);
            }
            Mouse::End { .. } | Mouse::Part { .. } | Mouse::Slide { .. } => self.settle(cx),
            Mouse::Box { from, to } => self.box_is_drawn(from, to, window, cx),
        }
        cx.notify();
    }

    /// The line is there already. On something that is cut out, this is what the person means.
    fn clicked_at(&mut self, x: f32, window: &mut Window, cx: &mut Context<Self>) {
        if self.unclear().is_some() {
            return;
        }
        let scope = self.scope(&self.tracks(window));
        let time = scope.time(x);
        let changes = self.cutter.changes();
        let cuts = changes.cuts.iter().filter(|it| it.is_out());
        let below = cuts.filter(|it| it.part.has(time));
        // Of several, the shortest, because the others can be reached beside it.
        if let Some(part) = below.map(|it| it.part).min_by_key(Part::length) {
            self.tool = Tool::CutOut;
            let choose = Order::Choose(Moment::At(part.from), Moment::At(part.to));
            return self.give(&[choose], window, cx);
        }
        let is_off = time < changes.start || changes.end.is_some_and(|end| time >= end);
        if is_off {
            self.tool = Tool::Trim;
        }
    }

    fn box_is_drawn(
        &mut self,
        from: Point,
        to: Point,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let place = self.place(window);
        let (one, other) = (place.on_desk(from), place.on_desk(to));
        let is_click = (one.0 - other.0).abs() < A_DRAG || (one.1 - other.1).abs() < A_DRAG;
        let here = self.here();
        if is_click {
            let changes = self.cutter.changes();
            let mut all = changes.hidden.iter().rev();
            let below = all.find(|it| it.area_at(here).is_some_and(|area| area.has(from)));
            self.ways.hidden = below.map(|it| it.id);
            return;
        }
        // As by voice: from the beginning to the end, because too much can be seen and taken back.
        let hide = Order::Hide(At::Area(Area::between(from, to)), Stretch::Everything);
        self.give(&[hide], window, cx);
        self.ways.hidden = self.cutter.changes().hidden.iter().map(|it| it.id).max();
    }

    /// Edges snap to the line for now, to other cuts, to remembered places, and to where something is hidden. Not to where they were
    /// themselves, or nobody could move them only a little. `line` is where that line was before, because it goes along.
    fn snapped(&self, time: Millis, what: Pulled, line: Millis, scope: &Scope) -> Millis {
        let changes = self.cutter.changes();
        let own = pulled_part(what, &self.now_of(&self.cutter));
        let stays = pulled_part(Pulled::Stays, &self.now_of(&self.cutter));
        let cuts = changes.cuts.iter().filter(|it| it.is_out());
        let cuts = cuts.map(|it| it.part);
        let hidden = changes.hidden.iter().map(|it| it.during);
        let parts = cuts.chain(hidden).chain(stays);
        let parts = parts.filter(|it| Some(*it) != own);
        let ends = parts.flat_map(|it| [it.from, it.to]);
        let marks = self.recorded.marks.iter().copied();
        let always = [Millis(0), self.recorded.length, line];
        scope.snapped(time, ends.chain(marks).chain(always))
    }

    /// Beyond the edge of a timeline that shows only a part, the view goes along.
    fn scope_at(&mut self, x: f32, tracks: &super::timeline::Tracks) -> Scope {
        let scope = self.scope(tracks);
        let over = if x < 0.0 {
            x
        } else {
            (x - tracks.width).max(0.0)
        };
        if over != 0.0 && !self.timeline.close.is_all() {
            self.timeline.close = scope.moved(over);
        }
        self.scope(tracks)
    }

    /// A wheel goes closer and back around the mouse. One that tilts goes along the timeline, as two fingers do, and with Command or Control
    /// those go closer.
    pub(super) fn timeline_scrolled(
        &mut self,
        event: &ScrollEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tracks = self.tracks(window);
        let scope = self.scope(&tracks);
        let x = f32::from(event.position.x) - tracks.left;
        let keys = &event.modifiers;
        self.timeline.close = match event.delta {
            ScrollDelta::Lines(lines) if keys.shift || lines.x.abs() > lines.y.abs() => {
                scope.moved(-(lines.x + lines.y) * 40.0)
            }
            ScrollDelta::Lines(lines) => scope.closer(BY_LINE.powf(lines.y), x),
            ScrollDelta::Pixels(by) if main_key(keys) => {
                scope.closer(BY_POINT.powf(f32::from(by.y)), x)
            }
            ScrollDelta::Pixels(by) => {
                let (across, down) = (f32::from(by.x), f32::from(by.y));
                scope.moved(-if across.abs() > down.abs() {
                    across
                } else {
                    down
                })
            }
        };
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn timeline_pinched(
        &mut self,
        event: &PinchEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tracks = self.tracks(window);
        let x = f32::from(event.position.x) - tracks.left;
        self.timeline.close = self.scope(&tracks).closer(1.0 + event.delta, x);
        cx.notify();
    }
}

/// From a place in the window to one on the desk, in points.
fn on_desk(at: gpui::Point<Pixels>) -> (f32, f32) {
    (
        f32::from(at.x) - crate::editors::TOOLS,
        f32::from(at.y) - crate::editors::TITLE,
    )
}
