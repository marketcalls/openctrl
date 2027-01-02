//! How the bar looks.

use super::{Bar, BarEvent, drag};
use crate::engine::Suggestion;
use crate::icon::{self, Icon};
use crate::parts::{Button, Kind, SEMIBOLD, pressable, surface};
use crate::place::SMALLEST;
use crate::scene_view::{SceneView, with_finished_steps};
use crate::updates::News;
use crate::voice::{NOTHING_HEARD, SOON_OVER, meter};
use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use openctrl_core::{Part, Scene};

impl Bar {
    fn typing(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let has_text = !self.input.read(cx).text().trim().is_empty();
        let (ground, arrow) = if has_text {
            (theme.action, theme.on_action)
        } else {
            (theme.quiet, theme.muted)
        };
        let go = pressable("go", "Do it")
            .debug_selector(|| "Do it".into())
            .size(px(34.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .bg(ground)
            .on_click(cx.listener(|this, _, window, cx| this.submit_typed(window, cx)))
            .child(Icon::Return.draw(icon::SIZE, arrow));
        let pointer = div()
            .h(px(34.0))
            .flex_none()
            .flex()
            .items_center()
            .self_start()
            .child(match &self.listening {
                Some(now) => meter(now.level, theme).into_any_element(),
                None => self.ear().unwrap_or_else(|| {
                    Icon::Pointer
                        .draw(icon::SIZE, theme.pointer)
                        .into_any_element()
                }),
            });
        let line = div()
            .flex()
            .items_end()
            .gap(px(8.0))
            .pl(px(15.0))
            .pr(px(7.0))
            .py(px(7.0))
            .child(pointer)
            .child(
                div()
                    .debug_selector(|| "the text".into())
                    .flex_1()
                    .min_w_0()
                    .pl(px(4.0))
                    .py(px(5.0))
                    .text_size(px(17.0))
                    .line_height(px(24.0))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::click_into_text))
                    .child(self.input.clone()),
            )
            .children(self.microphone(has_text, cx))
            .child(go);
        let rows = self.suggestions.iter().enumerate();
        let rows: Vec<_> = rows
            .map(|(place, suggestion)| self.suggestion(place, suggestion, cx))
            .collect();
        let list = (!rows.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .px(px(6.0))
                .pt(px(6.0))
                .pb(px(6.0))
                .border_t_1()
                .border_color(theme.line)
                .children(rows)
        });
        let news = self.news.as_ref().filter(|_| !has_text);
        let news = news.map(|news| self.card(news, cx));
        let about = self.about_words.clone();
        let about = about.or_else(|| match (&self.listening, self.open) {
            (Some(now), _) if now.muted => Some(NOTHING_HEARD.into()),
            (Some(now), _) if now.soon_over => Some(SOON_OVER.into()),
            (None, Some(_)) => self.trouble_in_words(),
            _ => None,
        });
        let about = about.map(|about| {
            div()
                .debug_selector(|| "about the words".into())
                .pl(px(15.0))
                .pr(px(if self.needs_settings { 7.0 } else { 15.0 }))
                .pb(px(if self.needs_settings { 7.0 } else { 10.0 }))
                .text_size(px(13.0))
                .line_height(px(18.0))
                .text_color(theme.muted)
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(div().flex_1().min_w_0().child(about))
                .children(self.needs_settings.then(|| self.speech_settings(cx)))
        });
        surface(theme)
            .child(line)
            .children(about)
            .children(list)
            .children(news)
    }

    /// Not beside words that were typed, because what is said would replace them.
    fn microphone(&self, has_text: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = &self.theme;
        let is_on = self.is_open() || self.asked_to_listen;
        if !is_on && (has_text || self.listening.is_some()) {
            return None;
        }
        let (label, ground, color) = match is_on {
            true => ("Stop listening", theme.pointer, theme.surface),
            false => ("Listen", theme.quiet, theme.text),
        };
        let button = pressable("microphone", label)
            .debug_selector(|| "microphone".into())
            .size(px(34.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .bg(ground)
            .active(|style| style.opacity(0.85))
            .on_click(cx.listener(|this, _, _, cx| this.turn_listening(cx)))
            .child(Icon::Microphone.draw(icon::SIZE, color));
        Some(button.into_any_element())
    }

    fn speech_settings(&self, cx: &mut Context<Self>) -> Button {
        let this = cx.weak_entity();
        Button::new(
            "Speech settings",
            Kind::Quiet,
            &self.theme,
            move |_, _, cx| {
                let _ = this.update(cx, |_, cx| {
                    cx.emit(BarEvent::WantsSettings(Some(Part::Speech)));
                });
            },
        )
    }

    /// The sign that it listens without a key.
    fn ear(&self) -> Option<AnyElement> {
        let open = self.open?;
        let meter = meter(open.level, &self.theme).debug_selector(|| "it listens".into());
        Some(meter.into_any_element())
    }

    /// Below what a task shows: whom the words would go to.
    fn listens_below(
        &self,
        scene: &Scene,
        has_keys: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let for_video = self.hears_for_video(cx);
        let says: SharedString = match scene {
            Scene::Question { .. } => self.can_be_said(has_keys, cx).unwrap_or_default().into(),
            Scene::Working(_) | Scene::Paused(_) if for_video => {
                "Say “stop”, or begin with “hey control”".into()
            }
            Scene::Numbers(_) if for_video => "Say “hey control” and a number".into(),
            _ if for_video => "Begin with “hey control”".into(),
            Scene::Working(_) | Scene::Paused(_) => "Say “stop”, or what to change".into(),
            Scene::Numbers(_) => "Say a number, such as “7” or “right click 7”".into(),
            _ => "What should I do next?".into(),
        };
        let says = match self.open {
            Some(_) => self.trouble_in_words().map_or(says, Into::into),
            // With the key that they hold.
            None if matches!(scene, Scene::Question { .. }) && self.is_listening() => says,
            None => self.told.as_ref().or(self.about_words.as_ref())?.into(),
        };
        let name = match self.open {
            None if self.about_words.is_some() => "why it does not listen".into(),
            _ => says.to_string(),
        };
        let theme = &self.theme;
        let line = div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .pl(px(15.0))
            .pr(px(7.0))
            .pb(px(7.0))
            .text_size(px(13.0))
            .line_height(px(18.0))
            .text_color(theme.muted)
            .children(self.ear())
            .child(
                div()
                    .debug_selector(move || name)
                    .flex_1()
                    .min_w_0()
                    .child(says),
            )
            .children(self.microphone(false, cx));
        Some(line.into_any_element())
    }

    /// No key presses its buttons, because Return and Escape belong to the line above.
    fn card(&self, news: &News, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let button = |label: &'static str, kind, now| {
            let this = cx.weak_entity();
            Button::new(label, kind, theme, move |_, _, cx| {
                let _ = this.update(cx, |_, cx| cx.emit(BarEvent::Update(now)));
            })
        };
        let (icon, color) = match news {
            News::Failed(_) => (Icon::Warning, theme.warning),
            _ => (Icon::Download, theme.text),
        };
        let (title, text, buttons) = match news {
            News::Ready(version) => (
                format!("openctrl {version} is ready"),
                "Takes a moment. Nothing you have set changes.".into(),
                vec![
                    button("Update and reopen", Kind::Main, true),
                    button("Not now", Kind::Quiet, false),
                ],
            ),
            News::Loading(version, percent) => (
                format!("openctrl {version} is loading"),
                format!("{percent} % is here. openctrl reopens by itself."),
                vec![],
            ),
            News::Waiting(version) => (
                format!("openctrl {version} is here"),
                "It starts as soon as the task that runs now has ended.".into(),
                vec![],
            ),
            News::Failed(why) => (
                "openctrl was not updated".into(),
                why.clone(),
                vec![button("OK", Kind::Quiet, false)],
            ),
        };
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(
                div()
                    .text_size(px(14.0))
                    .line_height(px(20.0))
                    .font_weight(SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .line_height(px(18.0))
                    .text_color(theme.muted)
                    .child(text),
            );
        let words = if buttons.is_empty() {
            words
        } else {
            words.child(div().pt(px(8.0)).flex().gap(px(8.0)).children(buttons))
        };
        div()
            .flex()
            .items_start()
            .gap(px(12.0))
            .px(px(15.0))
            .py(px(12.0))
            .border_t_1()
            .border_color(theme.line)
            .child(div().pt(px(2.0)).child(icon.draw(icon::SIZE, color)))
            .child(words)
    }

    /// This is the click that asks for the keyboard.
    fn click_into_text(&mut self, _: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !window.is_window_active() {
            cx.emit(BarEvent::WantsKeyboard);
        }
    }

    fn answer_field(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        div()
            .min_h(px(36.0))
            .flex()
            .items_center()
            .px(px(11.0))
            .py(px(7.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(theme.edge)
            .text_size(px(15.0))
            .line_height(px(20.0))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::click_into_text))
            .child(div().flex_1().min_w_0().child(self.input.clone()))
    }

    fn suggestion(
        &self,
        place: usize,
        suggestion: &Suggestion,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = &self.theme;
        let selected = self.selected == Some(place);
        let row = pressable(format!("suggestion {place}"), suggestion.label.clone())
            .debug_selector(|| format!("suggestion {place}"))
            .aria_selected(selected)
            .h(px(30.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(10.0))
            .rounded(px(5.0))
            .text_size(px(14.0))
            .line_height(px(20.0));
        let row = if selected { row.bg(theme.quiet) } else { row };
        row.on_hover(cx.listener(move |this, over: &bool, _, cx| {
            if *over {
                this.selected = Some(place);
                cx.notify();
            }
        }))
        .on_click(cx.listener(move |this, _, window, cx| {
            this.submit_suggestion(place, window, cx);
        }))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(suggestion.label.clone()),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(13.0))
                .text_color(theme.muted)
                .child(suggestion.note.clone()),
        )
    }
}

impl Render for Bar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.getting_ready {
            self.look_again_after_this_frame(window, cx);
        }
        let content = match &self.scene {
            None => with_finished_steps(0, self.typing(cx), &self.theme),
            Some(scene) if self.hears_for_task() => {
                let finished = match scene {
                    Scene::Working(progress) | Scene::Paused(progress) => progress.finished(),
                    _ => 0,
                };
                with_finished_steps(finished, self.typing(cx), &self.theme)
            }
            Some(scene) => {
                let this = cx.weak_entity();
                let view = SceneView::new(scene, &self.theme, move |pressed, _, cx| {
                    let _ = this.update(cx, |this, cx| this.press(pressed, cx));
                });
                let write = matches!(scene, Scene::Question { write: true, .. });
                let field = write.then(|| self.answer_field(cx).into_any_element());
                let view = view
                    .field(field)
                    .your_turn(self.your_turn.clone())
                    .read(&self.read)
                    .foot(self.listens_below(scene, window.is_window_active(), cx))
                    .steps_open(self.steps_open)
                    .can_show(self.can_show(scene))
                    .has_keyboard(window.is_window_active());
                div().child(view)
            }
        };
        let this = cx.weak_entity();
        let content = content
            .id("bar")
            .w(SMALLEST.width)
            .flex_none()
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::key_before_input))
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::drag));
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
                        cx.emit(BarEvent::Resized);
                    }
                });
            })
            .child(content)
            .child(drag::follow_the_mouse(cx.entity()))
    }
}
