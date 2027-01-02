//! How every state of a task looks: one bar, which grows into a card only to ask or to tell something.

use crate::icon::{self, Icon};
use crate::parts::{Button, HEADING, Kind, SEMIBOLD, pressable, surface};
use crate::theme::Theme;
use gpui::{
    AnyElement, App, Div, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    ScrollHandle, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};
use openctrl_core::{Action, Choice, Fix, Progress, Scene, State, Step, Weight};
use std::rc::Rc;

/// What a person did with the buttons of a scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    Action(Action),
    /// Puts the answer on the clipboard.
    Copy,
    Close,
    /// Opens or closes the list of steps.
    Steps,
}

/// So many characters fit next to the check mark.
const LONGEST_LINE: usize = 44;
/// With two buttons such as "Copy" and "Open it". What is longer gets lines of its own, because nothing may be cut off.
const LONGEST_BESIDE_BUTTONS: usize = 26;
/// The same with everything else that stands in the line. A button takes the room of its letters and of these more.
const WHOLE_LINE: usize = 48;
const AROUND_A_BUTTON: usize = 4;
const AROUND_ITS_ICON: usize = 3;
const STEPS: usize = 9;

/// A long order has more steps than a screen has room for. Half of one is cut off, so that everybody sees that there are more.
const MANY_STEPS: Pixels = px(338.0);

/// The button at the end of an order. Saying it does the same.
pub const SHOW_IT: &str = "Show it";

type Press = Rc<dyn Fn(Pressed, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct SceneView {
    scene: Scene,
    steps_open: bool,
    /// Whether the window in which the order ended can come to the front.
    can_show: bool,
    /// Keys are shown on the buttons only while they work.
    has_keyboard: bool,
    /// Where the person types their answer.
    field: Option<AnyElement>,
    foot: Option<AnyElement>,
    /// What stands above Resume.
    your_turn: Option<String>,
    /// How far a long answer has been read.
    read: ScrollHandle,
    theme: Theme,
    press: Press,
}

impl SceneView {
    pub fn new(
        scene: &Scene,
        theme: &Theme,
        press: impl Fn(Pressed, &mut Window, &mut App) + 'static,
    ) -> SceneView {
        SceneView {
            scene: scene.clone(),
            steps_open: false,
            can_show: false,
            has_keyboard: false,
            field: None,
            foot: None,
            your_turn: None,
            read: ScrollHandle::new(),
            theme: *theme,
            press: Rc::new(press),
        }
    }

    pub fn steps_open(mut self, open: bool) -> SceneView {
        self.steps_open = open;
        self
    }

    pub fn can_show(mut self, can_show: bool) -> SceneView {
        self.can_show = can_show;
        self
    }

    pub fn has_keyboard(mut self, has_keyboard: bool) -> SceneView {
        self.has_keyboard = has_keyboard;
        self
    }

    pub fn your_turn(mut self, says: Option<String>) -> SceneView {
        self.your_turn = says;
        self
    }

    pub fn read(mut self, read: &ScrollHandle) -> SceneView {
        self.read = read.clone();
        self
    }

    /// Below everything else.
    pub fn foot(mut self, foot: Option<AnyElement>) -> SceneView {
        self.foot = foot;
        self
    }

    pub fn field(mut self, field: Option<AnyElement>) -> SceneView {
        self.field = field;
        self
    }

    fn button(&self, label: &str, kind: Kind, pressed: Pressed) -> Button {
        let press = self.press.clone();
        Button::new(
            label.to_string(),
            kind,
            &self.theme,
            move |_, window, cx| {
                press(pressed, window, cx);
            },
        )
    }

    fn working(&self, progress: &Progress) -> Div {
        let bar = self.bar(Icon::Pointer, progress.now()).children(
            progress
                .position()
                .map(|position| self.steps_switch(position)),
        );
        let stop = self.button("Stop", Kind::Quiet, Pressed::Action(Action::Stop));
        let said = progress.said.as_deref().map(|said| {
            let said = long_text(said, ELEVEN_LINES);
            div().px(px(15.0)).pb(px(13.0)).child(said)
        });
        let ground = surface(&self.theme)
            .child(bar.child(stop.shortcut("esc esc")))
            .children(said);
        if !self.steps_open {
            return ground;
        }
        ground.child(self.all_steps(progress))
    }

    fn all_steps(&self, progress: &Progress) -> Div {
        let steps = progress.steps.iter().map(|step| self.step(step));
        div()
            .flex()
            .flex_col()
            .px(px(15.0))
            .py(px(8.0))
            .border_t_1()
            .border_color(self.theme.line)
            .children(steps)
    }

    /// The one line that is always 50 px high, so that nothing jumps.
    fn bar(&self, mark: Icon, label: &str) -> Div {
        let color = match mark {
            Icon::Pointer => self.theme.pointer,
            _ => self.theme.text,
        };
        div()
            .h(px(48.0)) // and a border of 1 px above and below
            .flex()
            .items_center()
            .gap(px(8.0))
            .pl(px(15.0))
            .pr(px(7.0))
            .child(mark.draw(icon::SIZE, color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pl(px(4.0))
                    .truncate()
                    .text_size(px(15.0))
                    .line_height(px(20.0))
                    .font_weight(SEMIBOLD)
                    .child(label.to_string()),
            )
    }

    fn steps_switch(&self, position: String) -> impl IntoElement {
        let press = self.press.clone();
        let arrow = if self.steps_open {
            Icon::Up
        } else {
            Icon::Down
        };
        pressable("steps", format!("Step {position}. Show all steps"))
            .debug_selector(|| "steps".into())
            .aria_expanded(self.steps_open)
            .on_click(move |_, window, cx| press(Pressed::Steps, window, cx))
            .h(px(34.0))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.0))
            .pr(px(6.0))
            .text_size(px(13.0))
            .line_height(px(18.0))
            .text_color(self.theme.muted)
            .child(position)
            .child(arrow.draw(px(14.0), self.theme.muted))
    }

    fn step(&self, step: &Step) -> Div {
        let theme = &self.theme;
        let mark = match step.state {
            State::Done(_) => Icon::Check.draw(icon::SIZE, theme.muted).into_any_element(),
            State::Now => Icon::Pointer
                .draw(icon::SIZE, theme.pointer)
                .into_any_element(),
            State::Failed => Icon::Warning
                .draw(icon::SIZE, theme.danger)
                .into_any_element(),
            State::Next => dot(theme),
        };
        let text = div().flex_1().min_w_0().truncate().child(step.text.clone());
        let text = match step.state {
            State::Now | State::Failed => text.font_weight(SEMIBOLD),
            State::Next => text.text_color(theme.muted),
            State::Done(_) => text,
        };
        let time = match step.state {
            State::Done(time) => Some(format!("{:.1} s", time.as_secs_f32())),
            _ => None,
        };
        div()
            .h(px(28.0))
            .flex()
            .items_center()
            .gap(px(12.0))
            .text_size(px(14.0))
            .line_height(px(20.0))
            .child(mark)
            .child(text)
            .children(time.map(|time| {
                div()
                    .flex_none()
                    .text_size(px(13.0))
                    .text_color(theme.muted)
                    .child(time)
            }))
    }

    fn card(
        &self,
        mark: Option<AnyElement>,
        title: &str,
        body: Option<AnyElement>,
        buttons: Vec<Button>,
    ) -> Div {
        let heading = div()
            .flex()
            .items_start()
            .gap(px(10.0))
            .children(mark.map(|mark| div().h(px(22.0)).flex().items_center().child(mark)));
        let title = div()
            .flex_1()
            .min_w_0()
            .text_size(px(16.0))
            .line_height(px(22.0))
            .font_weight(HEADING)
            .child(title.to_string());
        surface(&self.theme)
            .gap(px(12.0))
            .px(px(15.0))
            .pt(px(14.0))
            .pb(px(15.0))
            .child(heading.child(title))
            .children(body)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.0))
                    .pt(px(2.0))
                    .children(buttons),
            )
    }

    fn question(
        &self,
        title: &str,
        about: &str,
        choices: &[Choice],
        field: Option<AnyElement>,
    ) -> Div {
        let buttons = choices.iter().enumerate().map(|(number, choice)| {
            let kind = match choice.weight {
                Weight::Main => Kind::Main,
                Weight::Quiet | Weight::No => Kind::Quiet,
                Weight::Danger => Kind::Danger,
            };
            let button = self.button(&choice.label, kind, Pressed::Action(Action::Choose(number)));
            match choice.weight {
                Weight::Main | Weight::Danger if self.has_keyboard => button.shortcut("↩"),
                Weight::No if self.has_keyboard => button.shortcut("esc"),
                _ => button,
            }
        });
        let about = (!about.is_empty()).then(|| {
            long_text(about, ELEVEN_LINES)
                .px(px(13.0))
                .py(px(12.0))
                .rounded(px(6.0))
                .bg(self.theme.quiet)
                .into_any_element()
        });
        let body = match (about, field) {
            (Some(about), Some(field)) => {
                let both = div().flex().flex_col().gap(px(12.0));
                Some(both.child(about).child(field).into_any_element())
            }
            (about, field) => about.or(field),
        };
        let mark = Icon::Pointer.draw(icon::SIZE, self.theme.pointer);
        self.card(
            Some(mark.into_any_element()),
            title,
            body,
            buttons.collect(),
        )
    }

    /// Only to be read. Nothing here waits for the person.
    fn answer(&self, title: &str, body: &str, room: Pixels) -> Div {
        let title = (!title.is_empty()).then(|| {
            div()
                .text_size(px(16.0))
                .line_height(px(22.0))
                .font_weight(HEADING)
                .child(title.to_string())
        });
        let body = (!body.is_empty()).then(|| long_text(body, room).track_scroll(&self.read));
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .pt(px(4.0))
            .children(title)
            .children(body);
        surface(&self.theme).child(
            div()
                .flex()
                .items_start()
                .gap(px(8.0))
                .pl(px(15.0))
                .pr(px(7.0))
                .pt(px(8.0))
                .pb(px(13.0))
                .child(words)
                .child(self.small(Icon::Copy, "Copy", Pressed::Copy))
                .child(self.small(Icon::Close, "Close", Pressed::Close)),
        )
    }

    /// A button that is only there for those who look for it.
    fn small(&self, icon: Icon, label: &'static str, pressed: Pressed) -> impl IntoElement {
        let press = self.press.clone();
        let quiet = self.theme.quiet;
        pressable(label, label)
            .debug_selector(|| label.into())
            .on_click(move |_, window, cx| press(pressed, window, cx))
            .size(px(28.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .hover(move |style| style.bg(quiet))
            .active(|style| style.opacity(0.85))
            .child(icon.draw(icon::SIZE, self.theme.muted))
    }

    fn done(&self, what: &str, progress: &Progress, undo: Option<&str>, room: Pixels) -> Div {
        let show = self
            .can_show
            .then(|| self.button(SHOW_IT, Kind::Quiet, Pressed::Action(Action::Show)));
        let back = undo.map(|undo| {
            self.button(undo, Kind::Quiet, Pressed::Action(Action::Undo))
                .icon(Icon::Undo)
        });
        let buttons = show.into_iter().chain(back);
        let steps = (progress.steps.len() > 1).then(|| {
            let (finished, all) = (progress.finished(), progress.steps.len());
            self.steps_switch(format!("{finished} of {all}"))
        });
        let ending = ending(what, self.can_show, undo, steps.is_some(), self.steps_open);
        let all = (self.steps_open && steps.is_some()).then(|| {
            let all = self.all_steps(progress).id("all steps");
            let all = all.max_h(MANY_STEPS).overflow_y_scroll();
            match ending {
                Ending::Line { .. } => all.track_scroll(&self.read),
                Ending::Card => all, // "more" moves the words above
            }
        });
        let ground = match ending {
            Ending::Line { with_steps } => {
                let line = self.bar(Icon::Check, what);
                let line = line.children(steps.filter(|_| with_steps));
                surface(&self.theme).child(line.children(buttons))
            }
            Ending::Card => {
                let below = self.can_show || undo.is_some() || steps.is_some();
                let below = below.then(|| {
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.0))
                        .px(px(15.0))
                        .pb(px(15.0))
                        .children(buttons)
                        .children(steps)
                });
                self.answer("", what, room).children(below)
            }
        };
        ground.children(all)
    }

    /// Something is there now, and nobody has to do anything with it. So no button stands out.
    fn offer(&self, what: &str, buttons: &[String]) -> Div {
        let button = |(place, label): (usize, &String)| {
            let pressed = Pressed::Action(Action::Choose(place));
            self.button(label, Kind::Quiet, pressed)
        };
        let buttons = buttons.iter().enumerate().map(button);
        if what.chars().count() > LONGEST_BESIDE_BUTTONS {
            let (title, more) = what.split_once(". ").unwrap_or((what, ""));
            let mark = Icon::Check.draw(icon::SIZE, self.theme.text);
            let more = (!more.is_empty()).then(|| text(more).into_any_element());
            return self.card(
                Some(mark.into_any_element()),
                title,
                more,
                buttons.collect(),
            );
        }
        surface(&self.theme).child(self.bar(Icon::Check, what).children(buttons))
    }

    fn problem(&self, title: &str, what: &str, fix: Option<&Fix>) -> Div {
        let mark = Icon::Warning.draw(icon::SIZE, self.theme.warning);
        let button = match fix {
            Some(fix) => self.button(&fix.label, Kind::Main, Pressed::Action(Action::Fix)),
            None => self.button("OK", Kind::Quiet, Pressed::Close),
        };
        self.card(
            Some(mark.into_any_element()),
            title,
            Some(text(what).into_any_element()),
            vec![button],
        )
    }
}

impl RenderOnce for SceneView {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let field = self.field.take();
        let foot = self.foot.take();
        let room = room_for_an_answer(window, cx);
        let (finished, ground) = match &self.scene {
            Scene::Working(progress) => (progress.finished(), self.working(progress)),
            Scene::Paused(progress) => {
                let bar = self
                    .bar(Icon::Pause, why_paused(self.your_turn.as_ref(), progress))
                    .child(self.button("Resume", Kind::Main, Pressed::Action(Action::Resume)))
                    .child(self.button("Stop", Kind::Quiet, Pressed::Action(Action::Stop)));
                (progress.finished(), surface(&self.theme).child(bar))
            }
            Scene::Question {
                progress,
                title,
                about,
                choices,
                ..
            } => (
                progress.finished(),
                self.question(title, about, choices, field),
            ),
            Scene::Answer { title, text, .. } => (0, self.answer(title, text, room)),
            // The bar never keeps these. They stand on the screen and in other windows.
            Scene::Sketch(_) | Scene::Studio(_) => (0, div()),
            Scene::Numbers(_) => {
                let close = self.button("Hide", Kind::Quiet, Pressed::Close);
                let bar = self.bar(Icon::Pointer, "Which number?").child(close);
                (0, surface(&self.theme).child(bar))
            }
            Scene::Done {
                progress,
                text,
                undo,
            } => {
                let done = self.done(text, progress, undo.as_deref(), room);
                (progress.finished(), done)
            }
            Scene::Offer { text, buttons } => (0, self.offer(text, buttons)),
            Scene::Problem { title, text, fix } => (0, self.problem(title, text, fix.as_ref())),
        };
        with_finished_steps(finished, ground.children(foot), &self.theme)
    }
}

/// Whether an order had more than one step, so that somebody may want to see them after its end.
pub fn has_steps(scene: &Scene) -> bool {
    matches!(scene, Scene::Done { progress, .. } if progress.steps.len() > 1)
}

/// How the end of an order looks.
#[derive(Debug, PartialEq, Eq)]
enum Ending {
    Line {
        with_steps: bool,
    },
    /// Cut off, the line could hide what is missing.
    Card,
}

/// The steps are what matters least, so they give way to the words.
fn ending(
    what: &str,
    can_show: bool,
    undo: Option<&str>,
    has_steps: bool,
    steps_open: bool,
) -> Ending {
    let length = |text: &str| text.chars().count();
    let show = can_show.then(|| length(SHOW_IT) + AROUND_A_BUTTON);
    let back = undo.map(|undo| length(undo) + AROUND_A_BUTTON + AROUND_ITS_ICON);
    let buttons = show.unwrap_or(0) + back.unwrap_or(0);
    let fits = |beside: usize| {
        !what.contains('\n') && length(what) <= LONGEST_LINE && length(what) + beside <= WHOLE_LINE
    };
    match has_steps {
        true if fits(buttons + STEPS) => Ending::Line { with_steps: true },
        // Whoever has opened them needs the way back.
        true if steps_open => Ending::Card,
        _ if fits(buttons) => Ending::Line { with_steps: false },
        _ => Ending::Card,
    }
}

/// What the person does themselves at this moment comes first.
fn why_paused<'a>(your_turn: Option<&'a String>, progress: &'a Progress) -> &'a str {
    let why = your_turn.or(progress.waits_for.as_ref());
    why.map_or("Your turn", String::as_str)
}

/// How far the lines of finished steps reach out over the top left corner. The room is always there, so that the bar never
/// moves when they appear.
pub const ECHO: gpui::Pixels = px(13.0);

pub fn with_finished_steps(finished: usize, ground: impl IntoElement, theme: &Theme) -> Div {
    let lines = icon::finished_steps(finished, theme.step);
    div()
        .relative()
        .pl(ECHO)
        .pt(ECHO)
        .font_family(".SystemUIFont")
        .children(lines.map(|lines| lines.absolute().left_0().top_0()))
        .child(ground)
}

fn text(what: &str) -> Div {
    div()
        .text_size(px(14.0))
        .line_height(px(21.0))
        .child(SharedString::from(what.to_string()))
}

const ELEVEN_LINES: Pixels = px(231.0);

/// An answer is all that the person wanted, so it gets more of the screen than anything else, but never all of it.
fn room_for_an_answer(window: &Window, cx: &App) -> Pixels {
    const THIRTY_LINES: Pixels = px(630.0);
    let height = window.display(cx).map(|it| it.bounds().size.height * 0.6);
    height
        .unwrap_or(ELEVEN_LINES)
        .clamp(ELEVEN_LINES, THIRTY_LINES)
}

/// Scrolls when it is long. Whoever says yes has to be able to read all of it.
fn long_text(what: &str, room: Pixels) -> Stateful<Div> {
    text(what).id("long text").max_h(room).overflow_y_scroll()
}

fn dot(theme: &Theme) -> AnyElement {
    let dot = div().size(px(5.0)).rounded(px(3.0)).bg(theme.muted);
    div()
        .size(icon::SIZE)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(dot)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_says_why_it_waits() {
        let mut progress = Progress::default();
        assert_eq!(why_paused(None, &progress), "Your turn");
        progress.waits_for = Some("Password field in Browser".into());
        assert_eq!(why_paused(None, &progress), "Password field in Browser");
        let speaks = "I hear you".to_string();
        assert_eq!(why_paused(Some(&speaks), &progress), speaks);
    }

    /// The steps give way first, and then the words get a card of their own. Nothing is cut off.
    #[test]
    fn what_was_done_always_has_enough_room() {
        let line = |with_steps| Ending::Line { with_steps };
        let end = |words: usize, can_show, undo, steps, open| {
            ending(&"a".repeat(words), can_show, undo, steps, open)
        };
        assert_eq!(end(18, true, None, true, false), line(true));
        assert_eq!(end(28, true, None, true, false), line(true));
        assert_eq!(end(29, true, None, true, false), line(false));
        assert_eq!(end(29, true, None, true, true), Ending::Card);
        assert_eq!(end(38, true, None, true, false), Ending::Card);
        assert_eq!(end(44, false, None, false, false), line(false));
        assert_eq!(end(45, false, None, false, false), Ending::Card);
        assert_eq!(
            end(26, false, Some("Undo calendar"), false, false),
            line(false)
        );
        assert_eq!(ending("One\nTwo", false, None, false, false), Ending::Card);
    }
}
