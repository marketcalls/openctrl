//! One line of text to type into: typing, input methods, Backspace and Return. The caret always stays at the end. Selecting,
//! copying and pasting come with the real design.

use gpui::{
    App, Bounds, Context, EntityInputHandler, EventEmitter, FocusHandle, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Pixels, Point, Render, ShapedLine, SharedString,
    Styled, TextAlign, TextRun, UTF16Selection, UnderlineStyle, Window, canvas, div, fill, point,
    px, rgb, size,
};
use gpui::{ElementInputHandler, Hsla};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

const CARET_WIDTH: Pixels = px(2.0);

/// Return was pressed. Says how many characters a person sees, not which ones.
pub struct Submitted {
    pub chars: usize,
}

pub struct LineInput {
    focus: FocusHandle,
    placeholder: SharedString,
    text: String,
    /// The part, in bytes, that an input method may still change.
    unfinished: Option<Range<usize>>,
    /// The line as last drawn and where it began, so that an input method can put its list next to the text.
    drawn: Option<(ShapedLine, Point<Pixels>)>,
}

impl EventEmitter<Submitted> for LineInput {}

impl LineInput {
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        LineInput {
            focus: cx.focus_handle(),
            placeholder: placeholder.into(),
            text: String::new(),
            unfinished: None,
            drawn: None,
        }
    }

    pub fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    #[cfg(test)]
    fn text(&self) -> &str {
        &self.text
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.text.clear();
        self.unfinished = None;
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        // An input method that is still open decides about these keys itself.
        if event.keystroke.modifiers.modified() || self.unfinished.is_some() {
            return;
        }
        match event.keystroke.key.as_str() {
            "backspace" => {
                if let Some((start, _)) = self.text.grapheme_indices(true).next_back() {
                    self.text.truncate(start);
                    cx.notify();
                }
            }
            "enter" => {
                let chars = self.text.graphemes(true).count();
                if chars > 0 {
                    self.clear(cx);
                    cx.emit(Submitted { chars });
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    /// Puts `new` in place of `range`, or of the unfinished part, or at the end. Returns where it is now.
    fn replace(&mut self, range: Option<Range<usize>>, new: &str) -> Range<usize> {
        let end = self.text.len();
        let range = range
            .map(|range| self.byte(range.start)..self.byte(range.end))
            .or(self.unfinished.take())
            .unwrap_or(end..end);
        let new: String = new.chars().filter(|c| !c.is_control()).collect();
        self.text.replace_range(range.clone(), &new);
        self.unfinished = None;
        range.start..range.start + new.len()
    }

    /// The system counts in UTF-16. A position inside a character counts as its start, one after the text as its end.
    fn byte(&self, utf16: usize) -> usize {
        let mut units = 0;
        for (byte, character) in self.text.char_indices() {
            units += character.len_utf16();
            if units > utf16 {
                return byte;
            }
        }
        self.text.len()
    }

    fn utf16(&self, byte: usize) -> usize {
        self.text[..byte].encode_utf16().count()
    }

    fn shape(&self, window: &Window) -> ShapedLine {
        let style = window.text_style();
        let (text, color): (SharedString, Hsla) = if self.text.is_empty() {
            (self.placeholder.clone(), rgb(0x8a8a8a).into())
        } else {
            (self.text.clone().into(), style.color)
        };
        let unfinished = self.unfinished.clone().unwrap_or(0..0);
        let run = |len: usize, underline: Option<UnderlineStyle>| TextRun {
            len,
            font: style.font(),
            color,
            background_color: None,
            underline,
            strikethrough: None,
        };
        let line = UnderlineStyle {
            thickness: px(1.0),
            color: Some(color),
            wavy: false,
        };
        let runs = [
            run(unfinished.start, None),
            run(unfinished.len(), Some(line)),
            run(text.len() - unfinished.end, None),
        ];
        let runs: Vec<_> = runs.into_iter().filter(|run| run.len > 0).collect();
        let font_size = style.font_size.to_pixels(window.rem_size());
        window
            .text_system()
            .shape_line(text, font_size, &runs, None)
    }

    fn draw(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let line = self.shape(window);
        let caret = line.x_for_index(self.text.len());
        // A long text moves to the left, so that its end stays visible.
        let shift = (caret + CARET_WIDTH - bounds.size.width).max(px(0.0));
        let start = point(bounds.left() - shift, bounds.top());
        let height = window.line_height();
        // It fails only if a font cannot be drawn. The text is still there and can be submitted.
        let _ = line.paint(start, height, TextAlign::Left, None, window, cx);
        window.paint_quad(fill(
            Bounds::new(
                point(start.x + caret, bounds.top()),
                size(CARET_WIDTH, height),
            ),
            rgb(0xff3b74),
        ));
        self.drawn = Some((line, start));
    }
}

impl EntityInputHandler for LineInput {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.byte(range.start)..self.byte(range.end);
        *adjusted = Some(self.utf16(range.start)..self.utf16(range.end));
        Some(self.text[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let end = self.utf16(self.text.len());
        Some(UTF16Selection {
            range: end..end,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let range = self.unfinished.as_ref()?;
        Some(self.utf16(range.start)..self.utf16(range.end))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.unfinished = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A key such as Return can arrive here as a control character. It must not replace an unfinished text with nothing.
        if text.is_empty() || text.chars().any(|c| !c.is_control()) {
            self.replace(range, text);
            cx.notify();
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = self.replace(range, text);
        self.unfinished = (!range.is_empty()).then_some(range);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let (line, start) = self.drawn.as_ref()?;
        let left = start.x + line.x_for_index(self.byte(range.start));
        let right = start.x + line.x_for_index(self.byte(range.end));
        Some(Bounds::from_corners(
            point(left, bounds.top()),
            point(right, bounds.bottom()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

impl Render for LineInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (this, focus) = (cx.entity(), self.focus.clone());
        let field = canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                let handler = ElementInputHandler::new(bounds, this.clone());
                window.handle_input(&focus, handler, cx);
                this.update(cx, |this, cx| this.draw(bounds, window, cx));
            },
        );
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .w_full()
            .h(window.line_height())
            .overflow_hidden()
            .child(field.size_full())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AnyWindowHandle, Entity, TestAppContext, WindowHandle};
    use std::cell::RefCell;
    use std::rc::Rc;

    struct Field {
        window: WindowHandle<LineInput>,
        input: Entity<LineInput>,
        submitted: Rc<RefCell<Vec<usize>>>,
    }

    impl Field {
        fn new(cx: &mut TestAppContext) -> Field {
            let window = cx.add_window(|window, cx| {
                let input = LineInput::new("Type here", cx);
                window.focus(input.focus(), cx);
                input
            });
            let input = window.root(cx).unwrap();
            let submitted = Rc::new(RefCell::new(Vec::new()));
            let seen = submitted.clone();
            cx.update(|cx| {
                cx.subscribe(&input, move |_, event: &Submitted, _| {
                    seen.borrow_mut().push(event.chars);
                })
                .detach();
            });
            cx.run_until_parked();
            Field {
                window,
                input,
                submitted,
            }
        }

        fn any(&self) -> AnyWindowHandle {
            self.window.into()
        }

        fn text(&self, cx: &TestAppContext) -> String {
            self.input
                .read_with(cx, |input, _| input.text().to_string())
        }

        /// What an input method does while a person is still choosing.
        fn mark(&self, text: &str, cx: &mut TestAppContext) {
            let done = self.window.update(cx, |input, window, cx| {
                input.replace_and_mark_text_in_range(None, text, None, window, cx);
            });
            done.unwrap();
        }

        fn insert(&self, range: Option<Range<usize>>, text: &str, cx: &mut TestAppContext) {
            let done = self.window.update(cx, |input, window, cx| {
                input.replace_text_in_range(range, text, window, cx);
            });
            done.unwrap();
        }
    }

    #[gpui::test]
    fn characters_arrive_once(cx: &mut TestAppContext) {
        for text in ["é", "ü", "你好", "👍🏽"] {
            let field = Field::new(cx);
            cx.simulate_input(field.any(), text);
            assert_eq!(field.text(cx), text);
        }
    }

    #[gpui::test]
    fn an_unfinished_input_method_text_is_replaced_not_added(cx: &mut TestAppContext) {
        let field = Field::new(cx);
        field.insert(None, "a", cx);
        field.mark("n", cx);
        field.mark("ni", cx);
        assert_eq!(field.text(cx), "ani");
        field.insert(None, "你", cx);
        assert_eq!(field.text(cx), "a你");
        field.insert(None, "b", cx);
        assert_eq!(field.text(cx), "a你b");
    }

    #[gpui::test]
    fn holding_a_key_and_choosing_an_accent_replaces_the_letter(cx: &mut TestAppContext) {
        let field = Field::new(cx);
        field.insert(None, "👍e", cx);
        // The system counts in UTF-16, where the emoji before the letter has the length 2.
        field.insert(Some(2..3), "é", cx);
        assert_eq!(field.text(cx), "👍é");
    }

    #[gpui::test]
    fn a_range_outside_the_text_does_no_harm(cx: &mut TestAppContext) {
        let field = Field::new(cx);
        field.insert(None, "👍", cx);
        field.insert(Some(1..99), "x", cx); // starts in the middle of the emoji
        assert_eq!(field.text(cx), "x");
    }

    #[gpui::test]
    fn backspace_removes_a_whole_emoji(cx: &mut TestAppContext) {
        let field = Field::new(cx);
        cx.simulate_input(field.any(), "a👍🏽");
        cx.simulate_keystrokes(field.any(), "backspace");
        assert_eq!(field.text(cx), "a");
        cx.simulate_keystrokes(field.any(), "backspace backspace");
        assert_eq!(field.text(cx), "");
    }

    #[gpui::test]
    fn return_submits_and_clears(cx: &mut TestAppContext) {
        let field = Field::new(cx);
        cx.simulate_input(field.any(), "é👍🏽");
        cx.simulate_keystrokes(field.any(), "enter");
        assert_eq!(*field.submitted.borrow(), [2]);
        assert_eq!(field.text(cx), "");
        // Nothing typed, nothing to submit.
        cx.simulate_keystrokes(field.any(), "enter");
        assert_eq!(*field.submitted.borrow(), [2]);
    }

    #[gpui::test]
    fn return_does_not_submit_an_unfinished_input_method_text(cx: &mut TestAppContext) {
        let field = Field::new(cx);
        field.mark("ni", cx);
        cx.simulate_keystrokes(field.any(), "enter");
        assert!(field.submitted.borrow().is_empty());
        assert_eq!(field.text(cx), "ni");
    }
}
