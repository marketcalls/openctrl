//! The card with the timeline: the button to play, the times, and below them the recording from its beginning to its end. What is cut
//! out stays visible under a veil, so the timeline never changes its length and every moment keeps its place.
//!
//! - `timeline/scope.rs` counts: which part is in view, and where each moment stands.
//! - `timeline/paint.rs` paints. Only what is in view comes there, so an hour with hundreds of cuts costs no more than a minute.
//! - The small pictures and the loudness come from the [`Strip`](super::Strip), which makes them in the background.

mod paint;
mod scope;

pub use scope::{Close, NEAR, Scope};

use super::{FilmWindow, StripNow, screen::Shown};
use crate::editors::{PANEL, STRIP, Sign, TOOLS};
use crate::film::place::{BELOW, CARD, SIDE};
use crate::film::rows::{Press, Pulled};
use crate::film::tip::{tip, with_main_key};
use crate::film::tools::Tool;
use crate::icon::Icon;
use crate::parts::{SEMIBOLD, pressable, reachable};
use gpui::{
    App, ClickEvent, Context, Div, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    RenderImage, Role, Stateful, StatefulInteractiveElement, Styled, Task, Window, div, px,
};
use openctrl_core::film::{Changes, Hidden, List, Loudness, Millis, Part, Recorded, Track};
use paint::{Painting, Veil};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// What is new of the small pictures and the loudness comes after this time, as long as they are made.
const NEWS: Duration = Duration::from_millis(250);
/// The line around the card and the room inside it, in points.
const IN_CARD: f32 = 17.0;
/// The button to play and the gap below it.
const PLAY: f32 = 36.0;
const GAP: f32 = 8.0;
/// How high the timeline itself is.
pub const TRACKS: f32 = 108.0;

/// Where the timeline is in the window, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tracks {
    pub left: f32,
    pub top: f32,
    pub width: f32,
}

#[derive(Default)]
pub struct Timeline {
    pub close: Close,
    /// As it was drawn last.
    width: f32,
    /// What the strip had last.
    news: Arc<StripNow>,
    asks: Option<Task<()>>,
    /// By their number. Only those that somebody has seen.
    pictures: BTreeMap<usize, Arc<RenderImage>>,
    /// What was black when they were made.
    hidden: Option<List<Hidden>>,
    lines: Option<Lines>,
}

/// The loudness as it was counted last, and for what.
struct Lines {
    of: (Scope, Arc<StripNow>, Loudness, Loudness),
    lines: Rc<Vec<(f32, f32)>>,
}

impl Timeline {
    pub fn width(&self) -> f32 {
        self.width
    }

    #[cfg(test)]
    pub fn waits(&self) -> bool {
        self.asks.is_some()
    }

    /// To see in a test what becomes of them.
    #[cfg(test)]
    pub fn kept(&self) -> Vec<std::sync::Weak<RenderImage>> {
        self.pictures.values().map(Arc::downgrade).collect()
    }

    /// The graphics card keeps none of them.
    pub fn clear(&mut self, cx: &mut App) {
        self.drop_pictures(cx);
        *self = Timeline::default();
    }

    fn drop_pictures(&mut self, cx: &mut App) {
        for picture in std::mem::take(&mut self.pictures).into_values() {
            cx.drop_image(picture, None);
        }
    }
}

impl FilmWindow {
    pub(super) fn tracks(&self, window: &Window) -> Tracks {
        let all = window.viewport_size();
        let (width, height) = (f32::from(all.width), f32::from(all.height));
        Tracks {
            left: TOOLS + SIDE + IN_CARD,
            top: height - STRIP - BELOW - CARD + 11.0 + PLAY + GAP,
            width: (width - TOOLS - PANEL - 2.0 * (SIDE + IN_CARD)).max(1.0),
        }
    }

    pub(super) fn scope(&self, tracks: &Tracks) -> Scope {
        Scope::new(self.recorded.length, tracks.width, self.timeline.close)
    }

    /// As it was drawn last.
    pub(super) fn scope_now(&self) -> Scope {
        let timeline = &self.timeline;
        Scope::new(self.recorded.length, timeline.width, timeline.close)
    }

    /// Comes to this moment if the timeline shows only a part that does not have it.
    pub(super) fn shows_in_timeline(&mut self, time: Millis) {
        self.timeline.close = self.scope_now().with(time);
    }

    /// Takes what the strip has by now, and comes again until it has everything.
    pub(super) fn follows_strip(&mut self, cx: &mut Context<Self>) {
        let Some(files) = &self.files else {
            self.timeline.asks = None;
            return;
        };
        let now = files.strip.now();
        if !Arc::ptr_eq(&now, &self.timeline.news) {
            self.timeline.news = now.clone();
            cx.notify();
        }
        self.timeline.asks = (!now.is_complete).then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(NEWS).await;
                let _ = this.update(cx, |this, cx| this.follows_strip(cx));
            })
        });
    }

    /// Everything that is in view, ready to be painted.
    fn paints(&mut self, scope: &Scope, cx: &mut Context<Self>) -> Painting {
        let changes = self.shown().changes().clone();
        let cells = match &self.files {
            _ if self.is_only_sound() => Vec::new(), // all of them would be black
            Some(files) => scope.cells(files.strip.pictures()),
            None => Vec::new(),
        };
        let wanted = cells.iter().map(|it| it.index);
        self.asks_for_pictures(wanted, &changes, cx);
        let pictures = cells.into_iter().map(|cell| {
            let picture = self.timeline.pictures.get(&cell.index).cloned();
            (cell, picture)
        });
        let pictures = pictures.collect();
        let lines = self.lines(scope, &changes);
        // Only the tool for it shows which one is chosen, because only there it can be changed.
        let chosen = self.now_of(self.shown()).hidden;
        let chosen = chosen.filter(|_| self.tool == Tool::Hide);
        let hidden = changes.hidden.iter().filter_map(|it| {
            let (left, right) = scope.part(it.during)?;
            Some((left, right, chosen == Some(it.id)))
        });
        let marks = self.recorded.marks.iter().map(|it| scope.x(*it));
        let is_seen = |x: &f32| (-4.0..=self.timeline.width + 4.0).contains(x);
        let held = self.held();
        Painting {
            width: self.timeline.width,
            pictures,
            lines,
            veils: veils(&left_out(&changes, &self.recorded), scope),
            hidden: hidden.collect(),
            marks: marks.filter(is_seen).collect(),
            held: held.and_then(|(what, part)| {
                let (left, right) = scope.part(part)?;
                Some((left, right, !matches!(what, Pulled::Hidden)))
            }),
            now: Some(scope.x(self.here())).filter(is_seen),
            theme: self.theme,
        }
    }

    /// Only for the places that are in view. Everything that shows more than it may now goes at once.
    fn asks_for_pictures(
        &mut self,
        wanted: impl Iterator<Item = usize>,
        changes: &Changes,
        cx: &mut Context<Self>,
    ) {
        if self.timeline.hidden.as_ref() != Some(&changes.hidden) {
            self.timeline.drop_pictures(cx);
            self.timeline.hidden = Some(changes.hidden.clone());
        }
        let Some(files) = &self.files else { return };
        for index in wanted {
            if self.timeline.pictures.contains_key(&index) {
                continue;
            }
            let picture = files.strip.picture(index, changes).and_then(Shown::new);
            if let Some(picture) = picture {
                self.timeline.pictures.insert(index, picture.picture);
            }
        }
    }

    /// How loud it is, as it will be in the finished video: where each line stands, and from 0 to 1 how long it is.
    fn lines(&mut self, scope: &Scope, changes: &Changes) -> Rc<Vec<(f32, f32)>> {
        let news = self.timeline.news.clone();
        let of = (*scope, news.clone(), changes.voice, changes.computer);
        if let Some(lines) = &self.timeline.lines
            && (lines.of.0, lines.of.2, lines.of.3) == (of.0, of.2, of.3)
            && Arc::ptr_eq(&lines.of.1, &of.1)
        {
            return lines.lines.clone();
        }
        let tracks = [Track::Voice, Track::Computer].into_iter();
        let tracks: Vec<(&[u8], f32)> = tracks
            .filter_map(|track| {
                let number = self.recorded.tracks.number(track)?;
                let loudness = news.loudness.get(number)?;
                Some((loudness.as_slice(), changes.loudness(track).factor()))
            })
            .collect();
        let lines = scope.lines(news.each).into_iter().map(|(x, from, to)| {
            let loud = tracks.iter().map(|(numbers, factor)| {
                let part = numbers.get(from..to.min(numbers.len()));
                let loudest = part.unwrap_or_default().iter().max();
                f32::from(loudest.copied().unwrap_or(0)) / 255.0 * factor
            });
            (x, loud.fold(0.0, f32::max).min(1.0))
        });
        let lines = Rc::new(lines.collect::<Vec<_>>());
        self.timeline.lines = Some(Lines {
            of,
            lines: lines.clone(),
        });
        lines
    }

    pub(super) fn card(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let tracks = self.tracks(window);
        self.timeline.width = tracks.width;
        // While it plays, the line for now stays in view.
        if self.plays() {
            let here = self.here();
            self.shows_in_timeline(here);
        }
        let scope = self.scope(&tracks);
        let painting = self.paints(&scope, cx);
        let theme = self.theme;
        let times = scope.times().into_iter().map(|(words, x)| {
            div()
                .absolute()
                .left(px(x))
                .top_0()
                .text_size(px(11.0))
                .line_height(px(14.0))
                .text_color(theme.muted)
                .whitespace_nowrap()
                .child(words)
        });
        let times: Vec<_> = times.collect();
        let (here, length) = (self.here(), self.recorded.length);
        let timeline = reachable(div().id("timeline"), &theme)
            .role(Role::Slider)
            .aria_label("Timeline")
            .aria_value(format!("{here} of {length}"))
            .aria_numeric_value(here.0 as f64 / 1_000.0)
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(length.0 as f64 / 1_000.0)
            .debug_selector(|| "Timeline".into())
            .relative()
            .w(px(tracks.width))
            .h(px(TRACKS))
            .flex_none()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                // Every other key does the same here as anywhere else.
                if event.keystroke.key == "space" {
                    let order = this.play_or_pause();
                    this.give(&[order], window, cx);
                    cx.stop_propagation();
                }
            }))
            .on_scroll(cx.listener(Self::timeline_scrolled))
            .on_pinch(cx.listener(Self::timeline_pinched))
            .children(times)
            .child(painting.ground(self.handles(&scope), cx))
            .children(painting.words())
            .child(painting.front());
        div()
            .id("card")
            .debug_selector(|| "card".into())
            .absolute()
            .left(px(SIDE))
            .right(px(SIDE))
            .bottom(px(BELOW))
            .h(px(CARD))
            .flex()
            .flex_col()
            .gap(px(GAP))
            .px(px(IN_CARD - 1.0)) // the line takes the rest
            .pt(px(10.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(theme.line)
            .bg(theme.surface)
            .occlude()
            .child(self.play_row(cx))
            .child(timeline)
    }

    /// Where the mouse shows that it can pull something.
    fn handles(&self, scope: &Scope) -> Vec<f32> {
        let held = self.held().and_then(|(_, part)| scope.part(part));
        held.map_or_else(Vec::new, |(left, right)| vec![left, right])
    }

    fn play_row(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let quiet = |words: String| {
            div()
                .flex_none()
                .text_size(px(13.0))
                .line_height(px(18.0))
                .text_color(theme.muted)
                .whitespace_nowrap()
                .child(words)
        };
        let all = (!self.timeline.close.is_all()).then(|| {
            crate::editors::action("Show all of it", &theme)
                .text_color(theme.text)
                .tooltip(tip("", with_main_key!("0"), &theme))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.timeline.close = Close::default();
                    cx.notify();
                }))
        });
        let after = self.after_the_cut().map(|length| {
            quiet(format!("After the cut: {length}"))
                .flex_shrink(1.0)
                .min_w_0()
                .truncate()
        });
        div()
            .h(px(PLAY))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(self.play_button(cx))
            .child(
                div()
                    .flex_none()
                    .text_size(px(15.0))
                    .line_height(px(20.0))
                    .font_weight(SEMIBOLD)
                    .whitespace_nowrap()
                    .child(self.here().to_string()),
            )
            .child(quiet(format!("of {}", self.recorded.length)))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .gap(px(2.0))
                    .child(self.step_button(true, cx))
                    .child(self.step_button(false, cx)),
            )
            .child(div().flex_1())
            .children(all)
            .children(after)
    }

    fn play_button(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let (name, icon) = match self.plays() {
            true => ("Pause", Icon::Pause),
            false => ("Play", Icon::Play),
        };
        let words = self.play_or_pause().in_words();
        reachable(pressable(name, name), &theme)
            .debug_selector(move || name.into())
            .tooltip(tip(words, "Space", &theme))
            .size(px(34.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(17.0))
            .bg(theme.action)
            .hover(|button| button.opacity(0.9))
            .active(|button| button.opacity(0.8))
            .child(icon.draw(px(15.0), theme.on_action))
            .on_click(cx.listener(|this, _, window, cx| {
                let order = this.play_or_pause();
                this.give(&[order], window, cx);
            }))
    }

    fn step_button(&self, back: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = self.theme;
        let (name, sign, key) = match back {
            true => ("One picture back", Sign::FrameBack, "\u{2190}"),
            false => ("One picture further", Sign::FrameOn, "\u{2192}"),
        };
        let words = Press::Step { back }.in_words().unwrap_or_default();
        reachable(pressable(name, name), &theme)
            .debug_selector(move || name.into())
            .tooltip(tip(words, key, &theme))
            .size(px(28.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .hover(|button| button.bg(theme.quiet))
            .child(sign.draw(px(16.0), theme.muted))
            .on_click(cx.listener(move |this, _, _, cx| this.steps(back, cx)))
    }

    /// How long the video is once the chosen part is gone. Nothing if nothing is, because then it is as long as it was.
    pub(super) fn after_the_cut(&self) -> Option<Millis> {
        let shown = self.shown();
        let mut changes = shown.changes().clone();
        if self.tool == Tool::CutOut
            && let Some(part) = shown.chosen()
        {
            changes.cut_out(part);
        }
        let length = Millis::from(changes.cuts(&self.recorded).length());
        (length != self.recorded.length).then_some(length)
    }
}

/// Everything that is not in the finished video, as the person sees it: what lies over each other is one.
fn left_out(changes: &Changes, recorded: &Recorded) -> Vec<Part> {
    let mut all: Vec<Part> = changes
        .left_out(recorded)
        .into_iter()
        .map(|it| Part {
            from: it.start.into(),
            to: it.end.into(),
        })
        .collect();
    all.sort_by_key(|it| it.from);
    let mut merged: Vec<Part> = Vec::new();
    for part in all {
        match merged.last_mut().filter(|last| part.from <= last.to) {
            Some(last) => last.to = last.to.max(part.to),
            None => merged.push(part),
        }
    }
    merged
}

/// Those in view. If many stand so close together that nobody can tell them apart, they are one.
fn veils(all: &[Part], scope: &Scope) -> Vec<Veil> {
    let mut veils: Vec<Veil> = Vec::new();
    for part in all {
        let Some((left, right)) = scope.part(*part) else {
            continue;
        };
        match veils.last_mut().filter(|last| left - last.right < 0.5) {
            Some(last) => (last.right, last.words) = (right, None),
            None => {
                let words = out_in_words(part.length());
                let words = (right - left >= width_of(&words)).then_some(words);
                veils.push(Veil { left, right, words });
            }
        }
    }
    veils
}

/// So wide a veil has to be for these words and a little room beside them. All of them are figures and a few letters, so it does not
/// have to be exact.
fn width_of(words: &str) -> f32 {
    words.len() as f32 * 6.6 + 10.0
}

/// Such as "6 s out", and "1:20 out" after a minute.
fn out_in_words(length: Millis) -> String {
    match length.0 {
        0..1_000 => format!("0.{} s out", (length.0 / 100).max(1)),
        1_000..10_000 if length.0 % 1_000 >= 100 => {
            format!("{}.{} s out", length.0 / 1_000, length.0 % 1_000 / 100)
        }
        1_000..60_000 => format!("{} s out", length.0 / 1_000),
        _ => format!("{length} out"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(from: u64, to: u64) -> Part {
        Part::between(Millis(from), Millis(to))
    }

    #[test]
    fn it_says_how_much_is_out_as_people_do() {
        let words = |length| out_in_words(Millis(length));
        assert_eq!(words(6_000), "6 s out");
        assert_eq!(words(6_420), "6.4 s out");
        assert_eq!(words(40), "0.1 s out");
        assert_eq!(words(640), "0.6 s out");
        assert_eq!(words(42_700), "42 s out");
        assert_eq!(words(80_000), "1:20 out");
    }

    #[test]
    fn what_lies_over_each_other_is_one_veil() {
        let recorded = Recorded {
            length: Millis(48_000),
            ..Recorded::default()
        };
        let mut changes = Changes::default();
        for it in [
            part(12_000, 18_000),
            part(16_000, 20_000),
            part(30_000, 31_000),
        ] {
            changes.cut_out(it);
        }
        changes.start = Millis(2_000);
        let out = left_out(&changes, &recorded);
        assert_eq!(
            out,
            [part(0, 2_000), part(12_000, 20_000), part(30_000, 31_000)]
        );
        let scope = Scope::new(recorded.length, 910.0, Close::default());
        let words: Vec<_> = veils(&out, &scope).into_iter().map(|it| it.words).collect();
        assert_eq!(
            words,
            [None, Some("8 s out".into()), None],
            "only where it fits"
        );
    }

    /// Hundreds of cuts in an hour are a few points wide. Nobody can tell them apart, and nobody has to wait for them.
    #[test]
    fn many_cuts_beside_each_other_become_few() {
        let scope = Scope::new(Millis(3_600_000), 910.0, Close::default());
        let all: Vec<_> = (0..3_000)
            .map(|it| part(it * 1_200, it * 1_200 + 600))
            .collect();
        assert!(veils(&all, &scope).len() < 950);
        let near = Scope::new(Millis(3_600_000), 910.0, scope.closer(360.0, 400.0));
        assert!(veils(&all, &near).len() < 12);
    }
}
