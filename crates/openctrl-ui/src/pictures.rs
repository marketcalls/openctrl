//! Draws every state into pictures, without opening a window, to compare them with the design:
//!
//!     cargo test -p openctrl-ui pictures -- --ignored
//!
//! They land in `target/pictures/`, or in the folder that `OPENCTRL_PICTURES` names.
#![allow(clippy::unwrap_used, reason = "a test ends when something is missing")]

mod modes;
mod sketches;

use crate::bar::Bar;
use crate::bar::tests::FakeEngine;
use crate::bubble::Bubble;
use crate::events::Events;
use crate::hint::{self, Help, Hint, HintWindow};
use crate::home::tests::{FakeHome, FakeShortcuts, preferences};
use crate::home::{
    AboutMicrophone, Commands, Connected, Model, NotConnected, Preferences, SavedTask, SpeechModel,
    Understands,
};
use crate::note::{Card, Frame, Words};
use crate::numbers::Sheet;
use crate::place::{Display, Mark, Spot};
use crate::scene_view::SceneView;
use crate::settings::tests::known_apps;
use crate::settings::{self, Page, SettingsWindow, View};
use crate::setup::tests::calculator;
use crate::setup::{self, SetupWindow, Step};
use crate::theme::Theme;
use crate::updates::News;
use crate::updates::tests::{FakeUpdater, new_version, updates};
use crate::voice::{Listening, Moment, Open};
use gpui::{
    AnyWindowHandle, AppContext, Bounds, Context, Entity, HeadlessAppContext, IntoElement,
    ParentElement, Pixels, Render, Rgba, Styled, Window, div, px, rgb, size,
};
use gpui_platform_apple::AppleTextSystem;
use openctrl_core::answer::ByVoice;
use openctrl_core::screen::Place;
use openctrl_core::settings::{AiChoice, Appearance, Settings, SpeechBy};
use openctrl_core::{Choice, Fix, It, Part, Progress, Scene, State, Step as TaskStep, Way, Weight};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// The examples of the design.
#[expect(clippy::too_many_lines, reason = "a list of cases")]
fn scenes() -> Vec<(Scene, bool)> {
    let step = |text: &str, state| TaskStep {
        text: text.into(),
        state,
    };
    let done = State::Done(Duration::from_millis(400));
    let progress = Progress {
        title: "Reply to Priya and plan the call".into(),
        steps: vec![
            step("Found Priya’s message", done),
            step("Pressing Reply", State::Now),
            step("Write the answer", State::Next),
            step("Add it to the calendar", State::Next),
        ],
        ..Progress::default()
    };
    let mut finished = progress.clone();
    for step in &mut finished.steps {
        step.state = done;
    }
    let choice = |label: &str, weight| Choice {
        label: label.into(),
        weight,
    };
    vec![
        (Scene::Working(progress.clone()), false),
        (Scene::Working(progress.clone()), true),
        (
            Scene::Working(Progress {
                said: Some("The moon is about 384,400 kilometres away.".into()),
                ..progress.clone()
            }),
            false,
        ),
        (Scene::Paused(progress.clone()), false),
        (Scene::Numbers(Vec::new()), false),
        (
            Scene::Question {
                progress: progress.clone(),
                title: "Send this to Priya Nair?".into(),
                about: "Hi Priya, Thursday at 3 works for me. Half an hour is fine, and yes, please bring last year’s numbers.".into(),
                choices: vec![
                    choice("Send", Weight::Main),
                    choice("Change it", Weight::Quiet),
                    choice("Don’t send", Weight::No),
                ],
                write: false,
                by_voice: ByVoice::WithNumber,
            },
            false,
        ),
        (
            Scene::Question {
                progress: Progress::default(),
                title: "Which one?".into(),
                about: "open studio".into(),
                choices: vec![
                    choice("Photo Studio", Weight::Quiet),
                    choice("Sound Studio", Weight::Quiet),
                    choice("The Very Long Name Studio Professional", Weight::Quiet),
                    choice("Cancel", Weight::No),
                ],
                write: false,
                by_voice: ByVoice::Plainly,
            },
            false,
        ),
        (
            Scene::Question {
                progress: progress.clone(),
                title: "What should the folder be called?".into(),
                about: String::new(),
                choices: vec![choice("Skip", Weight::No)],
                write: true,
                by_voice: ByVoice::Plainly,
            },
            false,
        ),
        (
            Scene::Answer {
                title: "Yes, until 4:30 pm".into(),
                text: "The call ends at 3:30, and the next thing on Thursday is the dentist.".into(),
                about: None,
                it: It::Answer,
            },
            false,
        ),
        (
            Scene::Answer {
                title: String::new(),
                text: "இந்தப் பக்கத்தில் மூன்று கட்டுரைகள் உள்ளன. முதலாவது நேற்று எழுதப்பட்டது, மற்ற இரண்டும் போன வாரம்."
                    .into(),
                about: None,
                it: It::Answer,
            },
            false,
        ),
        (
            Scene::Done {
                progress: Progress::default(),
                text: "The calculator and the page are open. The page was still loading when I looked at it last.".into(),
                undo: None,
            },
            false,
        ),
        (
            Scene::Done {
                progress: finished,
                text: "Sent, and in your calendar".into(),
                undo: Some("Undo calendar".into()),
            },
            false,
        ),
        (
            Scene::Problem {
                title: "I can’t see your screen".into(),
                text: "Screen Recording is off for openctrl. Turn it on, and I’ll carry on where I was.".into(),
                fix: Some(Fix {
                    label: "Open the setting".into(),
                    way: Way::Settings(Part::Permissions),
                }),
            },
            false,
        ),
    ]
}

struct Board {
    accent: Option<Rgba>,
}

impl Render for Board {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let side = |dark: bool| {
            let theme = Theme::new(dark, self.accent);
            let ground = if dark { 0x0f0b12 } else { 0xf3f2f4 };
            div()
                .flex_1()
                .h_full()
                .flex()
                .flex_col()
                .gap(px(24.0))
                .p(px(40.0))
                .bg(rgb(ground))
                .children(scenes().into_iter().map(|(scene, open)| {
                    SceneView::new(&scene, &theme, |_, _, _| {})
                        .steps_open(open)
                        .has_keyboard(true)
                }))
        };
        div()
            .size_full()
            .flex()
            .child(side(false))
            .child(side(true))
    }
}

fn draw(name: &str, accent: Option<Rgba>) {
    let text = Arc::new(AppleTextSystem::new());
    let renderer = gpui_platform::current_headless_renderer;
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), renderer);
    let board = |_: &mut Window, cx: &mut gpui::App| cx.new(|_| Board { accent });
    let window = cx.open_window(size(px(1040.0), px(1900.0)), board).unwrap();
    cx.run_until_parked();
    save(&mut cx, window.into(), name);
}

/// Notes next to what they are about, each on a page of an app.
struct Beside(Vec<(bool, Vec<Placed>)>);

type Placed = (Entity<Card>, Bounds<Pixels>, Entity<Frame>, Mark);

impl Render for Beside {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let at = |place: Bounds<Pixels>| {
            let (corner, size) = (place.origin, place.size);
            div()
                .absolute()
                .left(corner.x)
                .top(corner.y)
                .w(size.width)
                .h(size.height)
        };
        div()
            .size_full()
            .flex()
            .children(self.0.iter().map(|(dark, notes)| {
                let ground = if *dark { 0x2a2d2f } else { 0xffffff };
                let page = div().relative().w(px(700.0)).h_full().bg(rgb(ground));
                page.children(notes.iter().flat_map(|(card, place, frame, mark)| {
                    [
                        at(mark.window).child(frame.clone()),
                        at(*place).child(card.clone()),
                    ]
                }))
            }))
    }
}

#[test]
#[ignore = "draws pictures to look at"]
fn notes() {
    let text = Arc::new(AppleTextSystem::new());
    let renderer = gpui_platform::current_headless_renderer;
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), renderer);
    let all = [
        (
            "Yes, free until 4:30",
            "Before it: nothing since noon\nAfter it: the dentist at 4:30\nFriday is your day off",
            (450.0, 60.0, 157.0, 96.0),
        ),
        (
            "Here you change the paper size",
            "",
            (30.0, 260.0, 120.0, 28.0),
        ),
        (
            "",
            "மூன்றாவது பொத்தானை அழுத்தினால் பக்கம் சேமிக்கப்படும்.",
            (420.0, 380.0, 60.0, 30.0),
        ),
        ("The total is 28", "", (20.0, 500.0, 660.0, 40.0)),
    ];
    let board = |_: &mut Window, cx: &mut gpui::App| {
        let area = Bounds::new(gpui::Point::default(), size(px(700.0), px(640.0)));
        let display = Display {
            area,
            all: area,
            scale: 1.0,
        };
        let sides = [false, true].map(|dark| {
            let theme = Theme::new(dark, None);
            let notes = all.iter().map(|(title, text, (x, y, width, height))| {
                let words = Words {
                    title: (*title).into(),
                    text: (*text).into(),
                };
                let lines = text.lines().count() as f32;
                let tall = if lines > 0.0 && !title.is_empty() {
                    53.0 + 23.0 * lines
                } else {
                    58.0
                };
                let about = Place {
                    x: *x,
                    y: *y,
                    width: *width,
                    height: *height,
                };
                let note = size(px(280.0), px(tall));
                let spot = Spot::next_to(&[display], about, note).unwrap();
                let place = spot.note(note);
                let mark = spot.mark(place);
                let card = cx.new(|_| Card::new(words, Theme::new(dark, None)));
                let color = theme.pointer;
                (card, place, cx.new(|_| Frame { color, mark }), mark)
            });
            (dark, notes.collect())
        });
        cx.new(|_| Beside(sides.into()))
    };
    let window = cx.open_window(size(px(1400.0), px(640.0)), board).unwrap();
    cx.run_until_parked();
    save(&mut cx, window.into(), "notes.png");
}

/// A window of an app with numbers on what can be pressed.
struct Numbered([(bool, Entity<Sheet>); 2], Vec<Place>, Bounds<Pixels>);

impl Render for Numbered {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let at = |place: Bounds<Pixels>| {
            let corner = place.origin;
            let at = div().absolute().left(corner.x).top(corner.y);
            at.w(place.size.width).h(place.size.height)
        };
        let page = |(dark, sheet): &(bool, Entity<Sheet>)| {
            let (ground, thing) = match dark {
                true => (rgb(0x2a2a2c), rgb(0x48484a)),
                false => (rgb(0xffffff), rgb(0xe3dfe5)),
            };
            let things = self.1.iter().map(|place| {
                let corner = gpui::point(px(place.x), px(place.y));
                let size = size(px(place.width), px(place.height));
                at(Bounds::new(corner, size)).rounded(px(6.0)).bg(thing)
            });
            let page = div().relative().w(px(400.0)).h_full().bg(ground);
            page.children(things).child(at(self.2).child(sheet.clone()))
        };
        div().size_full().flex().children(self.0.iter().map(page))
    }
}

#[test]
#[ignore = "draws pictures to look at"]
fn numbers() {
    let text = Arc::new(AppleTextSystem::new());
    let renderer = gpui_platform::current_headless_renderer;
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), renderer);
    let mut places: Vec<_> = (0..12)
        .map(|it| Place {
            x: 20.0 + 125.0 * (it % 3) as f32,
            y: 20.0 + 50.0 * (it / 3) as f32,
            width: 110.0,
            height: 32.0,
        })
        .collect();
    // Small ones, close together, and one with three digits.
    places.extend((0..100).map(|it| Place {
        x: 20.0 + 36.0 * (it % 10) as f32,
        y: 230.0 + 26.0 * (it / 10) as f32,
        width: 24.0,
        height: 18.0,
    }));
    let board = |_: &mut Window, cx: &mut gpui::App| {
        let area = Bounds::new(gpui::Point::default(), size(px(400.0), px(500.0)));
        let display = Display {
            area,
            all: area,
            scale: 1.0,
        };
        let marks = crate::place::marks(&[display], &places).remove(0);
        let window = marks.window;
        let sheets = [false, true].map(|dark| {
            let (theme, marks) = (Theme::new(dark, None), marks.clone());
            (dark, cx.new(|_| Sheet { theme, marks }))
        });
        cx.new(|_| Numbered(sheets, places.clone(), window))
    };
    let window = cx.open_window(size(px(800.0), px(500.0)), board).unwrap();
    cx.run_until_parked();
    save(&mut cx, window.into(), "numbers.png");
}

/// The line to type into: empty, with words, and with suggestions.
struct Typing(Vec<Entity<Bar>>);

impl Render for Typing {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let bars = self.0.iter().cloned();
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .p(px(40.0))
            .bg(rgb(0xf3f2f4))
            .children(bars.map(|bar| div().h(px(150.0)).w_full().child(bar)))
    }
}

#[test]
#[ignore = "draws pictures to look at"]
fn typing() {
    let text = Arc::new(AppleTextSystem::new());
    let renderer = gpui_platform::current_headless_renderer;
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), renderer);
    let board = |window: &mut Window, cx: &mut gpui::App| {
        let words = [
            "",
            "cal",
            "Reply to Priya that Thursday at 3 works, and add it to my calendar",
            "அம்மாவுக்கு நான் 6 மணிக்கு வருவேன்னு message எழுது",
            "Chrome open करके कल का weather search करो",
            "Calculator తెరువు, ಕನ್ನಡ, മലയാളം, বাংলা, ગુજરાતી, ਪੰਜਾਬੀ, ଓଡ଼ିଆ, اردو",
        ];
        let home = preferences(Rc::default(), cx);
        let news = [
            News::Ready("0.1.1".into()),
            News::Loading("0.1.1".into(), 40),
            News::Waiting("0.1.1".into()),
            News::Failed("The file is not the one we signed, so I kept version 0.1.0.".into()),
        ];
        let words = words.into_iter().map(|words| (words, None));
        let news = news.into_iter().map(|news| ("", Some(news)));
        let bars = words.chain(news).map(|(words, news)| {
            cx.new(|cx| {
                let engine = Rc::new(FakeEngine::default());
                let mut bar =
                    Bar::new(engine, home.clone(), Ok(()), Events::new(false), window, cx);
                bar.write(words, cx);
                bar.set_news(news, cx);
                bar
            })
        });
        let bars = bars.collect();
        cx.new(|_| Typing(bars))
    };
    let window = cx.open_window(size(px(520.0), px(1600.0)), board).unwrap();
    cx.run_until_parked();
    save(&mut cx, window.into(), "typing.png");
}

/// What a person sees while they speak: in the bar, and in the bubble for a field.
#[test]
#[ignore = "draws pictures to look at"]
fn listening() {
    let text = Arc::new(AppleTextSystem::new());
    let renderer = gpui_platform::current_headless_renderer;
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), renderer);
    let now = |words: &str| Listening {
        level: 0.7,
        words: words.into(),
        ..Listening::default()
    };
    let long = "Tell Priya that Thursday at 3 works for me, that half an hour is fine, and that I bring last year’s numbers \
                along with the plan for the next one";
    let moments = [
        Moment::Starting,
        Moment::Listening(now("")),
        Moment::Listening(now("Reply to Priya that Thursday")),
        Moment::Listening(Listening {
            soon_over: true,
            ..now(long)
        }),
        Moment::Listening(Listening {
            muted: true,
            ..Listening::default()
        }),
        Moment::Finishing {
            words: "Reply to Priya that Thursday".into(),
        },
        Moment::Kept {
            words: "See you at five".into(),
            why: "Something else came to the front.".into(),
        },
        Moment::Problem {
            title: "I can’t hear you".into(),
            text: "openctrl may not use the microphone yet.".into(),
            fix: Some(("Open the settings".into(), Part::Speech)),
        },
    ];
    let why = "Speech has to be loaded once. The settings do that.".to_string();
    let hands_free = [
        Moment::Quiet,
        Moment::Open(Open::default()),
        Moment::Open(Open {
            level: 0.7,
            ..Open::default()
        }),
        Moment::Open(Open {
            plays: true,
            ..Open::default()
        }),
        Moment::Closed { why, pauses: false },
    ];
    let looks = [("light", Appearance::Light), ("dark", Appearance::Dark)];
    let looks = looks.into_iter().flat_map(|(look, appearance)| {
        let hands_free = (format!("hands-free-{look}.png"), hands_free.to_vec());
        let held = (format!("listening-{look}.png"), moments.to_vec());
        [hands_free, held].map(|(name, moments)| (name, appearance, moments))
    });
    for (name, appearance, moments) in looks {
        let board = move |window: &mut Window, cx: &mut gpui::App| {
            let home = FakeHome {
                first: Settings {
                    appearance,
                    ..Settings::default()
                },
                ..FakeHome::default()
            };
            let home = preferences(Rc::new(home), cx);
            let bars = moments.iter().map(|moment| {
                cx.new(|cx| {
                    let engine = Rc::new(FakeEngine::default());
                    let mut bar =
                        Bar::new(engine, home.clone(), Ok(()), Events::new(false), window, cx);
                    bar.hear(moment.clone(), window, cx);
                    bar
                })
            });
            let bars = bars.collect();
            let bubbles = moments.iter().map(|moment| {
                cx.new(|cx| {
                    let theme = home.read(cx).theme(window);
                    let mut bubble = Bubble::new(home.clone(), theme);
                    bubble.set(Some(moment.clone()), window, cx);
                    bubble
                })
            });
            let bubbles = bubbles.collect();
            cx.new(|_| Speaking { bars, bubbles })
        };
        let window = cx.open_window(size(px(1000.0), px(1500.0)), board).unwrap();
        cx.run_until_parked();
        save(&mut cx, window.into(), &name);
    }
}

struct Speaking {
    bars: Vec<Entity<Bar>>,
    bubbles: Vec<Entity<Bubble>>,
}

impl Render for Speaking {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let place = || div().h(px(176.0)).w_full();
        let bars = self.bars.iter().cloned();
        let bubbles = self.bubbles.iter().cloned();
        let column = || div().flex().flex_col().p(px(30.0));
        div()
            .size_full()
            .flex()
            .bg(rgb(0x8a8790))
            .child(
                column()
                    .w(px(560.0))
                    .children(bars.map(|bar| place().child(bar))),
            )
            .child(
                column()
                    .w(px(420.0))
                    .children(bubbles.map(|bubble| place().child(bubble))),
            )
    }
}

pub fn save(cx: &mut HeadlessAppContext, window: AnyWindowHandle, name: &str) {
    let picture = cx.capture_screenshot(window).unwrap();
    let usual = || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/pictures");
    let folder = std::env::var_os("OPENCTRL_PICTURES").map_or_else(usual, PathBuf::from);
    std::fs::create_dir_all(&folder).unwrap();
    picture.save(folder.join(name)).unwrap();
}

#[test]
#[ignore = "draws pictures to look at"]
fn states() {
    draw("states.png", None);
    draw("states-accent.png", Some(rgb(0x007aff)));
}

/// Every step of the first start, in light and in dark.
#[test]
#[ignore = "draws pictures to look at"]
fn first_start() {
    let text = Arc::new(AppleTextSystem::new());
    let renderer = gpui_platform::current_headless_renderer;
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), renderer);
    let steps = [
        ("1-choose", Step::Choose),
        ("2-key", Step::Connect),
        ("2-agent", Step::Connect),
        ("2-agent-waits", Step::Connect),
        ("3-allow", Step::Allow),
        ("3-allow-again", Step::Allow),
        ("4-try", Step::Try),
    ];
    for (look, appearance) in [("light", Appearance::Light), ("dark", Appearance::Dark)] {
        for (name, step) in steps {
            let home = FakeHome {
                first: Settings {
                    appearance,
                    ai: Some(AiChoice {
                        provider: "Big AI".into(),
                        address: None,
                        model: "small".into(),
                    }),
                    ..Settings::default()
                },
                known: vec![calculator("com.apple.calculator", "Calculator")],
                ..FakeHome::default()
            };
            home.granted.set([true, false, false]);
            let model = Model {
                id: "small".into(),
                name: "Small 5.5".into(),
                sees: Some(true),
                uses_tools: Some(true),
                price: Some((0.1, 0.5)),
                first: true,
            };
            let works = Connected {
                models: vec![model],
                has_key: true,
            };
            let agent = match name {
                "2-agent-waits" => Err(NotConnected::NotSignedIn { starts: true }),
                _ => Ok(Connected {
                    has_key: false,
                    ..works.clone()
                }),
            };
            let mut answers = home.answers.borrow_mut();
            answers.insert("Big AI".into(), Ok(works));
            answers.insert("Agent One".into(), agent);
            drop(answers);
            let shown = |window: &mut Window, cx: &mut gpui::App| {
                let shortcuts = Box::new(FakeShortcuts::default());
                let preferences = cx.new(|_| Preferences::new(Rc::new(home), shortcuts));
                let shown = preferences.clone();
                let setup = cx.new(|cx| {
                    let mut setup = SetupWindow::new(shown, window, cx);
                    setup.show_step(step, name.starts_with("2-agent"), window, cx);
                    setup
                });
                if name.ends_with("-again") {
                    preferences.update(cx, wants_new_start);
                }
                setup
            };
            let window = cx.open_window(setup::SIZE, shown).unwrap();
            cx.run_until_parked();
            save(&mut cx, window.into(), &format!("setup-{name}-{look}.png"));
        }
    }
}

/// What can stand in the way before openctrl runs.
#[test]
#[ignore = "draws pictures to look at"]
fn hints() {
    let text = Arc::new(AppleTextSystem::new());
    let renderer = gpui_platform::current_headless_renderer;
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), renderer);
    let hints = [
        (
            "not-installed",
            "openctrl is not installed yet",
            "Drag it to Applications and open it there.",
            Some("Show it in the Finder"),
            "Quit",
        ),
        (
            "older-runs",
            "An older openctrl is still running",
            "Quit it in the menu bar, then open this one again.",
            None,
            "Close",
        ),
    ];
    for (name, title, text, help, close) in hints {
        for (look, dark) in [("light", false), ("dark", true)] {
            let hint = Hint {
                title,
                text,
                help: help.map(|label| Help {
                    label,
                    press: Box::new(|| {}),
                }),
                close,
            };
            let shown = |window: &mut Window, cx: &mut gpui::App| {
                cx.new(|cx| HintWindow::new(hint, window, cx))
            };
            let window = cx.open_window(hint::SIZE, shown).unwrap();
            // A window without a screen tells once that it is light, and nothing before that lasts.
            cx.run_until_parked();
            window
                .update(&mut cx, |it, _, cx| it.set_look(dark, cx))
                .unwrap();
            cx.run_until_parked();
            save(&mut cx, window.into(), &format!("hint-{name}-{look}.png"));
        }
    }
}

/// The person has allowed the screen, and a task is in the way of the new start.
fn wants_new_start(preferences: &mut Preferences, cx: &mut Context<Preferences>) {
    preferences.ask_for(2, cx);
    let why = "A task still runs. Stop it or wait for its end, then click again.";
    preferences.set_not_again(Some(why), cx);
}

fn saved_tasks() -> Vec<SavedTask> {
    [
        ("Turn on Do Not Disturb", "2 steps. Last used today."),
        (
            "Export this picture as a PDF called harbour.pdf into the same folder",
            "4 steps. Last used yesterday.",
        ),
        (
            "Open my notes and show them in large letters",
            "3 steps. Last used 12 days ago.",
        ),
    ]
    .map(|(words, about)| SavedTask {
        words: words.into(),
        about: about.into(),
    })
    .into()
}

/// Every page of the settings, in light and in dark.
#[test]
#[ignore = "draws pictures to look at"]
#[expect(clippy::too_many_lines, reason = "a list of cases")]
fn settings_pages() {
    let text = Arc::new(AppleTextSystem::new());
    let renderer = gpui_platform::current_headless_renderer;
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), renderer);
    let pages = [
        ("general", View::Page(Page::General)),
        ("ai", View::Page(Page::Ai)),
        ("ai-key", View::Page(Page::Ai)),
        ("mcp", View::Page(Page::Mcp)),
        ("ai-search", View::Page(Page::Ai)),
        ("speech", View::Page(Page::Speech)),
        ("speech-built-in", View::Page(Page::Speech)),
        ("speech-hindi", View::Page(Page::Speech)),
        ("speech-ready", View::Page(Page::Speech)),
        ("speech-headset", View::Page(Page::Speech)),
        ("speech-service", View::Page(Page::Speech)),
        ("speech-service-key", View::Page(Page::Speech)),
        ("saved", View::Page(Page::Saved)),
        ("safety", View::Page(Page::Safety)),
        ("safety-safe", View::Page(Page::Safety)),
        ("privacy", View::Page(Page::Privacy)),
        ("updates", View::Page(Page::Updates)),
        ("permissions", View::Permissions),
        ("permissions-again", View::Permissions),
        ("apps", View::HiddenApps),
        ("sites", View::HiddenSites),
        ("usual-sites", View::UsualSites),
        ("messengers", View::Messengers),
    ];
    for (look, appearance) in [("light", Appearance::Light), ("dark", Appearance::Dark)] {
        for (name, page) in pages {
            let second = match name.starts_with("safety") {
                true => "com.example.album",
                false => "example.org",
            };
            let mut home = FakeHome {
                first: Settings {
                    appearance,
                    hidden: vec!["com.example.diary".into(), second.into()],
                    ai: name.starts_with("ai").then(|| AiChoice {
                        provider: if name == "ai-search" {
                            "Router"
                        } else {
                            "Big AI"
                        }
                        .into(),
                        address: None,
                        model: "large".into(),
                    }),
                    asks: name == "safety-safe",
                    agents: name == "mcp",
                    speech: openctrl_core::settings::Speech {
                        sites: vec!["example.com".into()],
                        ..Default::default()
                    },
                    ..Settings::default()
                },
                known: known_apps(),
                saved: RefCell::new(saved_tasks()),
                ..FakeHome::default()
            };
            let model = |id: &str, name: &str, first| Model {
                id: id.into(),
                name: name.into(),
                first,
                sees: Some(true),
                uses_tools: Some(true),
                price: Some((2.0, 10.0)),
            };
            let models = vec![
                model("small", "Small 5.5", true),
                model("large", "Large 5.6", true),
                model("larger", "Larger 5.6", false),
            ];
            let works = Connected {
                models,
                has_key: true,
            };
            let mut answers = home.answers.borrow_mut();
            answers.insert("Router".into(), Ok(works.clone()));
            let refused = "Big AI did not accept this key.".to_string();
            answers.insert(
                "Big AI".into(),
                match name {
                    "ai-key" => Err(NotConnected::Failed(refused)),
                    _ => Ok(works),
                },
            );
            drop(answers);
            if name == "speech-ready" {
                let mut speech = home.speech.borrow_mut();
                speech.model = SpeechModel::Ready;
                speech.microphone_allowed = false;
            }
            if name == "speech-hindi" {
                home.first.speech.language = Some("hi-IN".into());
                let mut speech = home.speech.borrow_mut();
                speech.model = SpeechModel::Missing {
                    size: 31_845_599,
                    here: 0,
                };
                speech.larger = Some(SpeechModel::Missing {
                    size: 475_271_763,
                    here: 0,
                });
                speech.understands = Some(Understands {
                    language: "Hindi".into(),
                    others: vec!["Marathi".into(), "Urdu".into()],
                    commands: Commands::Few,
                });
            }
            if name == "speech-built-in" {
                let mut speech = home.speech.borrow_mut();
                speech.model = SpeechModel::BuiltIn { more: false };
                speech.larger = Some(SpeechModel::Missing {
                    size: 463_945_051,
                    here: 0,
                });
            }
            if name == "speech-headset" {
                let mut speech = home.speech.borrow_mut();
                speech.model = SpeechModel::Ready;
                speech.about_microphone =
                    Some(AboutMicrophone::InsteadOfHeadset("Built-in".into()));
            }
            if name.starts_with("speech-service") {
                home.first.speech.by = SpeechBy::Sarvam;
                home.speech.borrow_mut().service.has_key = name == "speech-service";
            }
            home.login.set(true);
            home.granted.set([true, false, false]);
            let shown = |window: &mut Window, cx: &mut gpui::App| {
                let shortcuts = Box::new(FakeShortcuts::default());
                let preferences = cx.new(|_| Preferences::new(Rc::new(home), shortcuts));
                let updater = FakeUpdater {
                    finds: Ok(Some(new_version())),
                    ..FakeUpdater::default()
                };
                let updates = updates(Rc::new(updater), &preferences, cx);
                updates.update(cx, |updates, cx| updates.look(cx));
                let shown = preferences.clone();
                let settings = cx.new(|cx| {
                    let mut settings = SettingsWindow::new(shown, updates, window, cx);
                    settings.show(page, window, cx);
                    settings
                });
                if name.ends_with("-again") {
                    preferences.update(cx, wants_new_start);
                }
                settings
            };
            let mut size = settings::SIZE;
            if name == "speech-headset" {
                size.height = px(900.0); // or the row for the microphone is out of view
            }
            let window = cx.open_window(size, shown).unwrap();
            cx.run_until_parked();
            if name == "ai-search" {
                let search = window.update(&mut cx, |settings, window, cx| {
                    settings.search_model("lar", window, cx);
                });
                search.unwrap();
                cx.run_until_parked();
            }
            save(
                &mut cx,
                window.into(),
                &format!("settings-{name}-{look}.png"),
            );
        }
    }
}
