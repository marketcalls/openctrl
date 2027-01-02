//! A small window near the bottom of the screen, for the time in which a person speaks into a field of another app. It never
//! takes the keyboard.

use crate::home::Preferences;
use crate::icon::{self, Icon};
use crate::panel::{self, Panel};
use crate::parts::{Button, Kind, SEMIBOLD, surface};
use crate::place;
use crate::theme::Theme;
use crate::voice::{Listening, Moment, NOTHING_HEARD, SOON_OVER, SPEAK_NOW, meter};
use gpui::{
    AppContext, Bounds, ClipboardItem, Context, Div, Entity, EventEmitter, InteractiveElement,
    IntoElement, ParentElement, Pixels, Point, Render, SharedString, Size, Styled, Task, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, div, px,
    size,
};
use openctrl_core::Part;
use std::time::Duration;

const WIDTH: Pixels = px(360.0);
const SMALLEST: Size<Pixels> = size(WIDTH, px(44.0));
/// Of a long text only the end is shown while the person speaks.
const MOST_SHOWN: usize = 150;
/// How long a person can read why nobody listens.
const PROBLEM_STAYS: Duration = Duration::from_secs(8);

/// Shows and hides the window. It is made at the first use, because many people never need it.
pub struct Bubbles {
    preferences: Entity<Preferences>,
    window: Option<WindowHandle<Bubble>>,
    /// Nothing means that there is nothing to see.
    moment: Option<Moment>,
    shown: bool,
    /// One at a time brings the window to what is wanted.
    following: bool,
    leaving: Option<Task<()>>,
}

/// The person wants to change something there.
pub struct WantsPart(pub Part);

impl EventEmitter<WantsPart> for Bubbles {}

impl Bubbles {
    pub fn new(preferences: Entity<Preferences>) -> Bubbles {
        Bubbles {
            preferences,
            window: None,
            moment: None,
            shown: false,
            following: false,
            leaving: None,
        }
    }

    pub fn hear(&mut self, moment: Moment, cx: &mut Context<Self>) {
        self.leaving = matches!(moment, Moment::Problem { .. } | Moment::Instead(_)).then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(PROBLEM_STAYS).await;
                let _ = this.update(cx, |this, cx| this.leave(cx));
            })
        });
        // The words are in the field now, so there is nothing more to say.
        self.moment = (!matches!(moment, Moment::Over(_))).then_some(moment);
        self.follow(cx);
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        self.moment = None;
        self.follow(cx);
    }

    fn says(&mut self, event: &BubbleEvent, cx: &mut Context<Self>) {
        match event {
            BubbleEvent::Closed => self.leave(cx),
            BubbleEvent::Wants(part) => {
                cx.emit(WantsPart(*part));
                self.leave(cx);
            }
            BubbleEvent::Resized => self.follow(cx),
        }
    }

    /// Not at once: showing and hiding makes the system call back into GPUI, which must not be busy with an update then.
    fn follow(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.following, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let done = this.update(cx, |this, _| {
                this.following = false;
                (this.moment.clone(), this.window, this.shown)
            });
            let Ok((moment, window, shown)) = done else {
                return;
            };
            let window = match (window, &moment) {
                (Some(window), _) => window,
                (None, None) => return,
                (None, Some(_)) => {
                    let opened = this.update(cx, |this, cx| {
                        this.following = true; // nobody opens a second one meanwhile
                        let preferences = this.preferences.clone();
                        cx.open_window(hidden_window(), move |window, cx| {
                            cx.new(|cx| {
                                let theme = preferences.read(cx).theme(window);
                                Bubble::new(preferences, theme)
                            })
                        })
                    });
                    let Ok(opened) = opened else { return };
                    let opened = opened.await;
                    if let Ok(window) = &opened {
                        let panel = window.update(cx, |_, window, _| Panel::of(window));
                        if let Ok(Some(panel)) = panel {
                            panel.prepare();
                        }
                    }
                    let _ = this.update(cx, |this, cx| {
                        this.following = false;
                        match opened {
                            Ok(window) => {
                                this.window = Some(window);
                                if let Ok(bubble) = window.entity(cx) {
                                    cx.subscribe(&bubble, |this, _, event, cx| {
                                        this.says(event, cx)
                                    })
                                    .detach();
                                }
                                this.follow(cx);
                            }
                            Err(error) => {
                                eprintln!("openctrl could not show that it listens: {error}");
                            }
                        }
                    });
                    return;
                }
            };
            let is_wanted = moment.is_some();
            let panel = window.update(cx, |bubble, window, cx| {
                bubble.set(moment, window, cx);
                (Panel::of(window), bubble.size)
            });
            let _ = this.update(cx, |this, _| this.shown = is_wanted);
            let Ok((Some(panel), size)) = panel else {
                return;
            };
            match (shown, is_wanted) {
                (_, true) => {
                    let displays = panel::displays();
                    let pointer = panel::pointer();
                    let pointer = cx.update(|cx| place::pointer(&displays, pointer, cx));
                    let place = place::at_bottom(&displays, pointer, size);
                    if shown {
                        // It stays on its display, also if the pointer has left that.
                        let middle = panel.corner().unwrap_or(place.origin);
                        panel.place(place::at_bottom(&displays, middle, size));
                        panel.renew_shadow();
                    } else {
                        panel.show(place, false);
                    }
                }
                (true, false) => panel.hide(),
                (false, false) => {}
            }
        })
        .detach();
    }

    #[cfg(test)]
    pub fn is_shown(&self) -> bool {
        self.shown
    }

    #[cfg(test)]
    pub fn window(&self) -> Option<WindowHandle<Bubble>> {
        self.window
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum BubbleEvent {
    Closed,
    Wants(Part),
    Resized,
}

pub struct Bubble {
    preferences: Entity<Preferences>,
    theme: Theme,
    moment: Option<Moment>,
    size: Size<Pixels>,
}

impl EventEmitter<BubbleEvent> for Bubble {}

impl Bubble {
    pub fn new(preferences: Entity<Preferences>, theme: Theme) -> Bubble {
        Bubble {
            preferences,
            theme,
            moment: None,
            size: SMALLEST,
        }
    }

    /// Nothing that was said stays here afterwards.
    pub fn set(&mut self, moment: Option<Moment>, window: &Window, cx: &mut Context<Self>) {
        self.theme = self.preferences.read(cx).theme(window);
        self.moment = moment;
        cx.notify();
    }

    fn button(
        &self,
        label: impl Into<SharedString>,
        kind: Kind,
        cx: &mut Context<Self>,
        press: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Button {
        let press = cx.listener(move |this, _, _, cx| press(this, cx));
        Button::new(label, kind, &self.theme, press)
    }

    fn content(&self, moment: &Moment, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let still = || meter(0.0, theme).into_any_element();
        let warning = || {
            Icon::Warning
                .draw(icon::SIZE, theme.warning)
                .into_any_element()
        };
        let close = |cx: &mut Context<Self>| {
            self.button("Close", Kind::Quiet, cx, |_, cx| {
                cx.emit(BubbleEvent::Closed);
            })
        };
        match moment {
            Moment::Starting => self.card(still(), quiet("One moment", theme), None, vec![]),
            Moment::Listening(now) => {
                let words = match now.words.trim() {
                    "" => quiet(SPEAK_NOW, theme),
                    words => plain(end_of(words)),
                };
                let icon = meter(now.level, theme).into_any_element();
                self.card(icon, words, about(now), vec![])
            }
            Moment::Finishing { words } => match words.trim() {
                "" => self.card(still(), quiet("One moment", theme), None, vec![]),
                words => self.card(still(), plain(end_of(words)), None, vec![]),
            },
            Moment::Kept { words, why } => {
                let copied = words.clone();
                let copy = self.button("Copy", Kind::Main, cx, move |_, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                    cx.emit(BubbleEvent::Closed);
                });
                let buttons = vec![copy, close(cx)];
                let why = format!("{why} Your words are still here.");
                self.card(warning(), plain(words.clone()), Some(why.into()), buttons)
            }
            Moment::Problem { title, text, fix } => {
                let fix = fix.clone().map(|(label, part)| {
                    self.button(label, Kind::Main, cx, move |_, cx| {
                        cx.emit(BubbleEvent::Wants(part));
                    })
                });
                let buttons = fix.into_iter().chain([close(cx)]).collect();
                let title = plain(title.clone()).font_weight(SEMIBOLD);
                self.card(warning(), title, Some(text.clone().into()), buttons)
            }
            Moment::Instead(why) => {
                let buttons = vec![close(cx)];
                self.card(warning(), plain(why.in_words()), None, buttons)
            }
            // Only the bar listens without a key.
            Moment::Called(_)
            | Moment::Over(_)
            | Moment::Open(_)
            | Moment::Aside(_)
            | Moment::Quiet
            | Moment::Closed { .. } => div(),
        }
    }

    fn card(
        &self,
        icon: gpui::AnyElement,
        words: Div,
        about: Option<SharedString>,
        buttons: Vec<Button>,
    ) -> Div {
        let theme = &self.theme;
        let about = about.map(|about| {
            div()
                .debug_selector(|| "about the words".into())
                .text_size(px(13.0))
                .line_height(px(18.0))
                .text_color(theme.muted)
                .child(about)
        });
        let buttons =
            (!buttons.is_empty()).then(|| div().pt(px(8.0)).flex().gap(px(8.0)).children(buttons));
        surface(theme)
            .w(WIDTH)
            .px(px(14.0))
            .py(px(11.0))
            .flex_row()
            .items_start()
            .gap(px(10.0))
            .child(div().h(px(20.0)).flex().items_center().child(icon))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(words)
                    .children(about)
                    .children(buttons),
            )
    }
}

fn plain(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(15.0))
        .line_height(px(20.0))
        .child(text.into())
}

fn quiet(text: &'static str, theme: &Theme) -> Div {
    plain(text).text_color(theme.muted)
}

fn about(now: &Listening) -> Option<SharedString> {
    match now {
        _ if now.muted => Some(NOTHING_HEARD.into()),
        _ if now.soon_over => Some(SOON_OVER.into()),
        _ => None,
    }
}

/// The last words, from the beginning of one.
fn end_of(words: &str) -> String {
    let count = words.chars().count();
    if count <= MOST_SHOWN {
        return words.into();
    }
    let end: String = words.chars().skip(count - MOST_SHOWN).collect();
    let from = end.find(' ').map_or(0, |space| space + 1);
    format!("…{}", &end[from..])
}

impl Render for Bubble {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = self.moment.clone().map(|now| self.content(&now, cx));
        let this = cx.weak_entity();
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_start()
            .on_children_prepainted(move |children, _, cx| {
                let size = children.first().map(|bounds| bounds.size);
                let _ = this.update(cx, |this, cx| {
                    if let Some(size) = size.filter(|size| *size != this.size) {
                        this.size = size;
                        cx.emit(BubbleEvent::Resized);
                    }
                });
            })
            .children(content)
    }
}

fn hidden_window() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            Point::default(),
            SMALLEST,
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
mod tests {
    use super::*;
    use crate::home::tests::preferences;
    use crate::voice::NoService;
    use gpui::{Modifiers, TestAppContext, VisualTestContext};
    use std::cell::RefCell;
    use std::rc::Rc;

    fn bubbles(cx: &mut TestAppContext) -> Entity<Bubbles> {
        cx.update(|cx| {
            let preferences = preferences(Rc::default(), cx);
            cx.new(|_| Bubbles::new(preferences))
        })
    }

    fn hear(bubbles: &Entity<Bubbles>, moment: Moment, cx: &mut TestAppContext) {
        bubbles.update(cx, |bubbles, cx| bubbles.hear(moment, cx));
        cx.run_until_parked();
    }

    fn is_shown(bubbles: &Entity<Bubbles>, cx: &TestAppContext) -> bool {
        bubbles.read_with(cx, |bubbles, _| bubbles.is_shown())
    }

    fn click(bubbles: &Entity<Bubbles>, name: &'static str, cx: &mut TestAppContext) {
        let window = bubbles.read_with(cx, |bubbles, _| bubbles.window().unwrap());
        let mut view = VisualTestContext::from_window(window.into(), cx);
        view.simulate_resize(size(px(400.0), px(300.0))); // the real one grows by itself
        view.run_until_parked();
        let button = view.debug_bounds(name).expect(name).center();
        view.simulate_click(button, Modifiers::none());
        view.run_until_parked();
    }

    fn kept() -> Moment {
        Moment::Kept {
            words: "see you at five".into(),
            why: "Something else came to the front.".into(),
        }
    }

    #[gpui::test]
    fn there_is_no_window_before_the_first_word(cx: &mut TestAppContext) {
        let bubbles = bubbles(cx);
        hear(&bubbles, Moment::Over("".into()), cx);
        assert!(cx.windows().is_empty());
        hear(&bubbles, Moment::Starting, cx);
        assert!(is_shown(&bubbles, cx));
        hear(&bubbles, Moment::Listening(Listening::default()), cx);
        assert_eq!(cx.windows().len(), 1);
    }

    #[gpui::test]
    fn it_goes_away_as_soon_as_the_words_are_in_the_field(cx: &mut TestAppContext) {
        let bubbles = bubbles(cx);
        hear(&bubbles, Moment::Starting, cx);
        let words = "see you at five".to_string();
        hear(&bubbles, Moment::Over(words.into()), cx);
        assert!(!is_shown(&bubbles, cx));
        let left = |bubbles: &Entity<Bubbles>, cx: &mut TestAppContext| {
            let window = bubbles.read_with(cx, |bubbles, _| bubbles.window().unwrap());
            window
                .update(cx, |bubble, _, _| bubble.moment.is_some())
                .unwrap()
        };
        assert!(!left(&bubbles, cx), "nothing that was said stays");
    }

    #[gpui::test]
    fn an_end_that_comes_before_the_window_is_there_counts(cx: &mut TestAppContext) {
        let bubbles = bubbles(cx);
        bubbles.update(cx, |bubbles, cx| {
            bubbles.hear(Moment::Starting, cx);
            bubbles.hear(Moment::Over("".into()), cx);
        });
        cx.run_until_parked();
        assert!(!is_shown(&bubbles, cx));
    }

    #[gpui::test]
    fn words_that_did_not_arrive_wait_until_they_are_copied(cx: &mut TestAppContext) {
        let bubbles = bubbles(cx);
        hear(&bubbles, kept(), cx);
        cx.executor().advance_clock(PROBLEM_STAYS * 20);
        cx.run_until_parked();
        assert!(is_shown(&bubbles, cx));
        click(&bubbles, "Copy", cx);
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some("see you at five"));
        assert!(!is_shown(&bubbles, cx));
    }

    #[gpui::test]
    fn a_problem_leads_to_the_settings_or_leaves(cx: &mut TestAppContext) {
        let bubbles = bubbles(cx);
        let wanted = Rc::new(RefCell::new(Vec::new()));
        let seen = wanted.clone();
        cx.update(|cx| {
            cx.subscribe(&bubbles, move |_, WantsPart(part): &WantsPart, _| {
                seen.borrow_mut().push(*part);
            })
            .detach();
        });
        let problem = || Moment::Problem {
            title: "I can’t hear you".into(),
            text: "No microphone is connected.".into(),
            fix: Some(("Open the settings".into(), Part::Speech)),
        };
        hear(&bubbles, problem(), cx);
        click(&bubbles, "Open the settings", cx);
        assert_eq!(*wanted.borrow(), [Part::Speech]);
        assert!(!is_shown(&bubbles, cx));

        hear(&bubbles, problem(), cx);
        cx.executor().advance_clock(PROBLEM_STAYS);
        cx.run_until_parked();
        assert!(!is_shown(&bubbles, cx));
        // The next words are not cut off by the time of the problem before.
        hear(&bubbles, problem(), cx);
        hear(&bubbles, Moment::Starting, cx);
        cx.executor().advance_clock(PROBLEM_STAYS);
        cx.run_until_parked();
        assert!(is_shown(&bubbles, cx));
    }

    /// The words are in the field already.
    #[gpui::test]
    fn why_this_computer_heard_them_can_be_read_for_a_moment(cx: &mut TestAppContext) {
        let bubbles = bubbles(cx);
        hear(&bubbles, Moment::Over("see you".into()), cx);
        assert!(!is_shown(&bubbles, cx));
        hear(&bubbles, Moment::Instead(NoService::NoCredit), cx);
        assert!(is_shown(&bubbles, cx));
        cx.executor().advance_clock(PROBLEM_STAYS);
        cx.run_until_parked();
        assert!(!is_shown(&bubbles, cx));
    }

    #[test]
    fn of_a_long_text_the_end_is_shown() {
        assert_eq!(end_of("see you at five"), "see you at five");
        let long = "नमस्ते ".repeat(60) + "at five";
        let shown = end_of(&long);
        assert!(shown.starts_with("…नमस्ते ") && shown.ends_with(" at five"));
        assert!(shown.chars().count() <= MOST_SHOWN + 1);
    }
}
