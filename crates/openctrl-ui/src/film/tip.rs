//! What one sees when the mouse rests on something: the words that do the same, and the key. So whoever uses the mouse learns what they
//! can say.

use crate::theme::Theme;
use gpui::{
    AnyView, App, AppContext, BoxShadow, Context, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, Styled, Window, div, px, rgba,
};

struct Tip {
    /// Empty if there are none.
    words: SharedString,
    /// Empty for none.
    key: &'static str,
    theme: Theme,
}

/// For `tooltip` of anything that can be pressed.
pub fn tip(
    words: impl Into<SharedString>,
    key: &'static str,
    theme: &Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let (words, theme) = (words.into(), *theme);
    move |_, cx| {
        let words = words.clone();
        cx.new(|_| Tip { words, key, theme }).into()
    }
}

/// The key with the one that gives orders on this computer, such as Command on a Mac.
macro_rules! with_main_key {
    ($key:literal) => {
        if crate::editors::MAC {
            concat!("\u{2318} ", $key)
        } else {
            concat!("Ctrl ", $key)
        }
    };
}
pub(super) use with_main_key;

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let shadow = BoxShadow::new(px(0.0), px(2.0), rgba(0x1f112629).into()).blur_radius(px(8.0));
        let key = (!self.key.is_empty())
            .then(|| div().flex_none().text_color(theme.muted).child(self.key));
        let say = format!("Say \u{201c}{}\u{201d}", self.words);
        let say = (!self.words.is_empty()).then_some(say);
        div()
            .debug_selector(|| "tip".into())
            .flex()
            .gap(px(10.0))
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(theme.line)
            .bg(theme.surface)
            .shadow(vec![shadow])
            .text_size(px(12.0))
            .line_height(px(16.0))
            .font_weight(FontWeight::NORMAL)
            .text_color(theme.text)
            .whitespace_nowrap()
            .children(say)
            .children(key)
    }
}
