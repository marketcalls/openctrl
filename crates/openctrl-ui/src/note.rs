//! An answer next to what it is about on the screen, with a frame around that and a line to it.
//!
//! Two windows, because every click has to go through the frame to the app below, but not through the note with its cross. They
//! exist only as long as they are shown.

use crate::home::Preferences;
use crate::icon::{self, Icon};
use crate::panel::{self, Panel};
use crate::parts::{SEMIBOLD, pressable, surface};
use crate::place::{Display, Mark, Spot};
use crate::theme::Theme;
use gpui::{
    AnyWindowHandle, AppContext, Bounds, Context, Div, Entity, EventEmitter, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Pixels, Point, Render, Size,
    StatefulInteractiveElement, Styled, Task, Window, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, div, px, size,
};
use openctrl_core::screen::Place;
use std::time::Duration;

const WIDTH: Pixels = px(280.0);
/// A longer answer needs the bar, where it can be scrolled and copied.
const LONGEST: usize = 200;
/// How often to look whether the person did something.
const LOOK_AGAIN: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    pub title: String,
    pub text: String,
}

impl Words {
    fn length(&self) -> usize {
        self.title.chars().count() + self.text.chars().count()
    }

    /// At least as large as it will be. Only to see where there is room.
    fn room(&self) -> Size<Pixels> {
        let lines = |text: &str| {
            let of_one = |line: &str| line.chars().count() / 16 + 1;
            text.lines().map(of_one).sum::<usize>() as f32
        };
        let gaps = self.text.lines().count() as f32 * 3.0;
        let height = (lines(&self.title) + lines(&self.text)) * 20.0 + gaps + 40.0;
        size(WIDTH, px(height))
    }
}

/// What a test replaces.
#[derive(Clone, Copy)]
pub struct System {
    pub displays: fn() -> Vec<Display>,
    pub touches: fn() -> u32,
    pub scrolls: fn() -> u32,
}

impl Default for System {
    fn default() -> System {
        System {
            displays: panel::displays,
            touches: panel::touches,
            scrolls: panel::scrolls,
        }
    }
}

/// Shows one note at a time.
pub struct Notes {
    preferences: Entity<Preferences>,
    pub system: System,
    card: Option<WindowHandle<Card>>,
    frame: Option<WindowHandle<Frame>>,
    /// Opens the windows, and closes them when it is time. Dropped with the note.
    keeping: Option<Task<()>>,
}

/// The person has closed it, or its time was over.
pub struct Left;

impl EventEmitter<Left> for Notes {}

impl Notes {
    pub fn new(preferences: Entity<Preferences>) -> Notes {
        Notes {
            preferences,
            system: System::default(),
            card: None,
            frame: None,
            keeping: None,
        }
    }

    /// Returns whether there is room for it. `stays` says for how long, and nothing means until the person closes it.
    pub fn show(
        &mut self,
        words: Words,
        about: Place,
        stays: Option<Duration>,
        cx: &mut Context<Self>,
    ) -> bool {
        self.leave(cx);
        if words.length() > LONGEST {
            return false;
        }
        let Some(spot) = Spot::next_to(&(self.system.displays)(), about, words.room()) else {
            return false;
        };
        let touches = self.system.touches;
        self.keeping = Some(cx.spawn(async move |this, cx| {
            let before = touches();
            if Self::open(&this, words, spot, cx).await.is_none() {
                return;
            }
            let mut left = stays;
            loop {
                cx.background_executor().timer(LOOK_AGAIN).await;
                left = left.map(|left| left.saturating_sub(LOOK_AGAIN));
                let over = this.update(cx, |this, cx| {
                    if touches() != before {
                        // Something else may be there by now.
                        close(&mut this.frame, cx);
                    }
                    if left == Some(Duration::ZERO) && !this.is_read(cx) {
                        this.close(cx);
                        cx.emit(Left);
                        return true;
                    }
                    this.card.is_none()
                });
                if over.unwrap_or(true) {
                    return;
                }
            }
        }));
        true
    }

    pub fn leave(&mut self, cx: &mut Context<Self>) {
        self.keeping = None;
        self.close(cx);
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        close(&mut self.card, cx);
        close(&mut self.frame, cx);
    }

    /// The pointer is on it.
    fn is_read(&self, cx: &mut Context<Self>) -> bool {
        let Some(card) = self.card else { return false };
        let is_on = card.update(cx, |card, window, _| {
            let corner = Panel::of(window)?.corner()?;
            Some(Bounds::new(corner, card.size).contains(&panel::pointer()))
        });
        is_on.ok().flatten().unwrap_or(false)
    }

    /// Both windows are made before one is shown, so that they come together.
    async fn open(
        this: &gpui::WeakEntity<Notes>,
        words: Words,
        spot: Spot,
        cx: &mut gpui::AsyncApp,
    ) -> Option<()> {
        let card = this.update(cx, |this, cx| {
            let preferences = this.preferences.clone();
            cx.open_window(hidden_window(), move |window, cx| {
                cx.new(|cx| Card::new(words, preferences.read(cx).theme(window)))
            })
        });
        let card = Self::opened(card.ok()?.await)?;
        let kept = this.update(cx, |this, cx| {
            this.card = Some(card);
            let entity = card.entity(cx).ok()?;
            cx.subscribe(&entity, |this, _, _: &Closed, cx| {
                this.leave(cx);
                cx.emit(Left);
            })
            .detach();
            Some(entity.read(cx).size)
        });
        let Ok(Some(size)) = kept else {
            let _ = card.update(cx, |_, window, _| window.remove_window());
            return None;
        };
        let at = spot.note(size);
        let mark = spot.mark(at);
        let frame = this.update(cx, |this, cx| {
            let preferences = this.preferences.clone();
            cx.open_window(hidden_window(), move |window, cx| {
                cx.new(|cx| Frame {
                    color: preferences.read(cx).theme(window).pointer,
                    mark,
                })
            })
        });
        let frame = Self::opened(frame.ok()?.await)?;
        if this.update(cx, |this, _| this.frame = Some(frame)).is_err() {
            let _ = frame.update(cx, |_, window, _| window.remove_window());
            return None;
        }
        if let Ok(Some(panel)) = frame.update(cx, |_, window, _| Panel::of(window)) {
            panel.prepare();
            panel.let_clicks_through();
            panel.show(mark.window, false);
        }
        // After the frame, because the line ends below it.
        if let Ok(Some(panel)) = card.update(cx, |_, window, _| Panel::of(window)) {
            panel.prepare();
            panel.show(at, false);
        }
        Some(())
    }

    fn opened<T>(window: gpui::Result<WindowHandle<T>>) -> Option<WindowHandle<T>> {
        window
            .inspect_err(|error| eprintln!("openctrl could not show a note: {error}"))
            .ok()
    }

    #[cfg(test)]
    pub fn shown(&self) -> (bool, bool) {
        (self.card.is_some(), self.frame.is_some())
    }
}

/// Not at once: hiding makes the system call back into GPUI, which must not be busy with an update then.
pub(crate) fn close<T: 'static, V: 'static>(
    window: &mut Option<WindowHandle<T>>,
    cx: &mut Context<V>,
) {
    let Some(window) = window.take().map(AnyWindowHandle::from) else {
        return;
    };
    cx.spawn(async move |_, cx| {
        if let Ok(Some(panel)) = window.update(cx, |_, window, _| Panel::of(window)) {
            panel.hide();
        }
        let _ = window.update(cx, |_, window, _| window.remove_window());
    })
    .detach();
}

struct Closed;

pub struct Card {
    words: Words,
    theme: Theme,
    size: Size<Pixels>,
}

impl EventEmitter<Closed> for Card {}

impl Card {
    pub fn new(words: Words, theme: Theme) -> Card {
        let size = words.room();
        Card { words, theme, size }
    }

    fn content(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let quiet = theme.quiet;
        let Words { title, text } = &self.words;
        // An answer in one long sentence has no title.
        let (head, rest) = match title.is_empty() {
            true => (text, ""),
            false => (title, text.as_str()),
        };
        let weight = match title.is_empty() {
            true => FontWeight::NORMAL,
            false => SEMIBOLD,
        };
        let heading = div()
            .flex()
            .items_start()
            .gap(px(10.0))
            .child(
                div()
                    .h(px(36.0))
                    .flex()
                    .items_center()
                    .child(Icon::Pointer.draw(icon::SIZE, theme.pointer)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .py(px(8.0))
                    .text_size(px(15.0))
                    .line_height(px(20.0))
                    .font_weight(weight)
                    .child(head.clone()),
            )
            .child(
                pressable("Close", "Close")
                    .debug_selector(|| "Close".into())
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Closed)))
                    .size(px(34.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.0))
                    .hover(move |style| style.bg(quiet))
                    .child(Icon::Close.draw(icon::SIZE, theme.text)),
            );
        let has_more = !rest.is_empty();
        let lines = has_more.then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .pl(px(26.0))
                .pr(px(12.0))
                .text_size(px(14.0))
                .line_height(px(20.0))
                .children(rest.lines().map(|line| div().child(line.to_string())))
        });
        surface(theme)
            .w(WIDTH)
            .pl(px(15.0))
            .pr(px(3.0))
            .pt(px(3.0))
            .pb(px(if has_more { 14.0 } else { 3.0 }))
            .child(heading)
            .children(lines)
    }
}

impl Render for Card {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = self.content(cx);
        let this = cx.weak_entity();
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .on_children_prepainted(move |children, _, cx| {
                let size = children.first().map(|bounds| bounds.size);
                let _ = this.update(cx, |this, _| this.size = size.unwrap_or(this.size));
            })
            .child(content)
    }
}

/// Around what the note is about, with the line to the note.
pub struct Frame {
    pub color: gpui::Rgba,
    pub mark: Mark,
}

impl Render for Frame {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let at = |place: Bounds<Pixels>| {
            div()
                .absolute()
                .left(place.origin.x)
                .top(place.origin.y)
                .w(place.size.width)
                .h(place.size.height)
        };
        div()
            .size_full()
            .relative()
            .child(
                at(self.mark.frame)
                    .rounded(px(8.0))
                    .border_2()
                    .border_color(self.color),
            )
            .child(at(self.mark.line).bg(self.color))
    }
}

pub(crate) fn hidden_window() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            Point::default(),
            size(WIDTH, px(120.0)),
        ))),
        window_background: WindowBackgroundAppearance::Transparent,
        titlebar: None,
        focus: false,
        show: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::home::tests::preferences;
    use gpui::{Modifiers, TestAppContext, VisualTestContext};
    use std::cell::Cell;
    use std::rc::Rc;

    thread_local!(static TOUCHES: Cell<u32> = const { Cell::new(0) });
    thread_local!(static SCROLLS: Cell<u32> = const { Cell::new(0) });

    /// One display, and a person who does nothing until a test says so.
    pub fn system() -> System {
        System {
            displays: || {
                let corner = Point::default();
                let area = Bounds::new(corner, size(px(1500.0), px(900.0)));
                let scale = 1.0;
                vec![Display {
                    area,
                    corner,
                    scale,
                }]
            },
            touches: || TOUCHES.get(),
            scrolls: || SCROLLS.get(),
        }
    }

    /// That is a touch as well.
    pub fn scroll() {
        SCROLLS.set(SCROLLS.get() + 1);
        touch();
    }

    /// The person clicks somewhere.
    pub fn touch() {
        TOUCHES.set(TOUCHES.get() + 1);
    }

    pub const ABOUT: Place = Place {
        x: 900.0,
        y: 400.0,
        width: 80.0,
        height: 30.0,
    };
    const STAYS: Option<Duration> = Some(Duration::from_secs(6));

    fn words(text: &str) -> Words {
        Words {
            title: "Yes, free until 4:30".into(),
            text: text.into(),
        }
    }

    fn notes(cx: &mut TestAppContext) -> Entity<Notes> {
        cx.update(|cx| {
            let preferences = preferences(Rc::default(), cx);
            cx.new(|_| {
                let mut notes = Notes::new(preferences);
                notes.system = system();
                notes
            })
        })
    }

    fn show(
        notes: &Entity<Notes>,
        text: &str,
        stays: Option<Duration>,
        cx: &mut TestAppContext,
    ) -> bool {
        let words = words(text);
        let shown = notes.update(cx, |notes, cx| notes.show(words, ABOUT, stays, cx));
        cx.run_until_parked();
        shown
    }

    /// The note, the frame, and how many windows there are.
    fn shown(notes: &Entity<Notes>, cx: &TestAppContext) -> (bool, bool, usize) {
        let (note, frame) = notes.read_with(cx, |notes, _| notes.shown());
        (note, frame, cx.windows().len())
    }

    fn wait(seconds: u64, cx: &mut TestAppContext) {
        cx.executor().advance_clock(Duration::from_secs(seconds));
        cx.run_until_parked();
    }

    #[gpui::test]
    fn a_note_comes_with_its_frame_and_both_leave_by_themselves(cx: &mut TestAppContext) {
        let notes = notes(cx);
        assert_eq!(shown(&notes, cx), (false, false, 0));
        assert!(show(&notes, "The dentist is at 4:30.", STAYS, cx));
        assert_eq!(shown(&notes, cx), (true, true, 2));
        wait(5, cx);
        assert_eq!(shown(&notes, cx), (true, true, 2));
        wait(2, cx);
        assert_eq!(shown(&notes, cx), (false, false, 0));
    }

    #[gpui::test]
    fn a_new_note_takes_the_place_of_the_old_one(cx: &mut TestAppContext) {
        let notes = notes(cx);
        show(&notes, "One.", STAYS, cx);
        wait(5, cx);
        show(&notes, "Two.", STAYS, cx);
        assert_eq!(shown(&notes, cx), (true, true, 2));
        wait(5, cx);
        assert_eq!(shown(&notes, cx), (true, true, 2), "it has its own time");
    }

    #[gpui::test]
    fn an_end_that_comes_before_the_windows_are_there_counts(cx: &mut TestAppContext) {
        let notes = notes(cx);
        notes.update(cx, |notes, cx| {
            notes.show(words("One."), ABOUT, STAYS, cx);
            notes.leave(cx);
        });
        cx.run_until_parked();
        assert_eq!(shown(&notes, cx), (false, false, 0));
    }

    #[gpui::test]
    fn the_cross_closes_it(cx: &mut TestAppContext) {
        let notes = notes(cx);
        show(&notes, "The dentist is at 4:30.", None, cx);
        wait(100, cx);
        assert_eq!(
            shown(&notes, cx),
            (true, true, 2),
            "nobody said for how long"
        );
        let card = notes.read_with(cx, |notes, _| notes.card.unwrap());
        let mut view = VisualTestContext::from_window(card.into(), cx);
        view.run_until_parked();
        let cross = view.debug_bounds("Close").unwrap().center();
        view.simulate_click(cross, Modifiers::none());
        view.run_until_parked();
        assert_eq!(shown(&notes, cx), (false, false, 0));
    }

    /// The page moves, and the frame would be around something else.
    #[gpui::test]
    fn after_a_click_or_a_scroll_the_frame_leaves_and_the_note_stays(cx: &mut TestAppContext) {
        let notes = notes(cx);
        show(&notes, "The dentist is at 4:30.", STAYS, cx);
        touch();
        wait(1, cx);
        assert_eq!(shown(&notes, cx), (true, false, 1));
        wait(6, cx);
        assert_eq!(shown(&notes, cx), (false, false, 0));
    }

    #[gpui::test]
    fn a_long_answer_belongs_into_the_bar(cx: &mut TestAppContext) {
        let notes = notes(cx);
        assert!(!show(&notes, &"word ".repeat(60), STAYS, cx));
        assert_eq!(shown(&notes, cx), (false, false, 0));
    }

    /// Where there is room is decided before anybody knows how large the note is.
    #[gpui::test]
    fn a_note_is_never_larger_than_the_room_that_was_looked_for(cx: &mut TestAppContext) {
        for (title, text) in [
            ("Yes", ""),
            ("", "It is the third button in the row above the text."),
            (
                "Yes, free until 4:30",
                "Before it: nothing since noon\nAfter it: the dentist at 4:30\nFriday is your day off",
            ),
            (
                "வியாழக்கிழமை மூன்று மணிக்கு நேரம் இருக்கிறது",
                "அதற்குப் பிறகு நான்கரை மணிக்கு மருத்துவர்.",
            ),
        ] {
            let words = Words {
                title: title.into(),
                text: text.into(),
            };
            let room = words.room();
            let card = cx.add_window(|_, _| Card::new(words, Theme::new(false, None)));
            cx.run_until_parked();
            let size = card.update(cx, |card, _, _| card.size).unwrap();
            assert!(
                size.height <= room.height && size.width == room.width,
                "{title}: {size:?} in {room:?}"
            );
        }
    }

    #[test]
    fn the_example_of_the_design_is_where_it_was_drawn() {
        let place = |x, y, width, height| Place {
            x,
            y,
            width,
            height,
        };
        let about = place(673.0, 586.0, 153.0, 92.0);
        let card = size(WIDTH, px(120.0));
        let mut displays = (system().displays)();
        displays[0].area.size.width = px(1440.0);
        let spot = Spot::next_to(&displays, about, card).unwrap();
        let at = spot.note(card);
        assert_eq!(at.right(), px(673.0 - 24.0));
        assert_eq!(at.left(), px(369.0));
        // There it was drawn by hand. Here the line meets the middle of the title.
        assert!((at.top() - px(589.0)).abs() <= px(3.0), "{at:?}");
    }
}
