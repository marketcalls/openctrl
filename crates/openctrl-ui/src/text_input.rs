//! The field that a person types into: grows with its text, and behaves like every other text field of the system.

use crate::edit::{By, Edit, Way};
use crate::theme::Theme;
use gpui::{
    App, AvailableSpace, Bounds, ClipboardItem, ContentMask, Context, CursorStyle, Element,
    ElementId, ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle,
    GlobalElementId, Hsla, InspectorElementId, InteractiveElement, IntoElement, KeyDownEvent,
    LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Pixels, Point, Render,
    Rgba, Role, SharedString, StatefulInteractiveElement, Style, Styled, TextAlign, TextRun,
    TextStyle, UTF16Selection, UnderlineStyle, Window, WrappedLine, div, fill, point, px, relative,
    size,
};
use std::ops::Range;

/// Windows and Linux share their keys, macOS has its own.
const MAC: bool = cfg!(target_os = "macos");

const CARET: Pixels = px(2.0);
const DOT: &str = "•";
/// More than that scrolls.
const MOST_LINES: f32 = 6.0;

pub enum TextEvent {
    /// The person changed the text. What an input method does counts too.
    Changed,
    /// Return was pressed. The field is empty now.
    Submitted(String),
}

pub struct TextInput {
    focus: FocusHandle,
    placeholder: SharedString,
    edit: Edit,
    theme: Theme,
    /// How the text was last drawn, to find the place under the pointer.
    drawn: Option<Drawn>,
    /// How far the text has moved up, if it is higher than the field.
    scroll: Pixels,
    /// Shows only dots, and gives its text to nobody else.
    secret: bool,
}

impl EventEmitter<TextEvent> for TextInput {}

impl TextInput {
    pub fn new(
        placeholder: impl Into<SharedString>,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Self {
        TextInput {
            focus: cx.focus_handle(),
            placeholder: placeholder.into(),
            edit: Edit::default(),
            theme: *theme,
            drawn: None,
            scroll: px(0.0),
            secret: false,
        }
    }

    /// In a window with several controls, where Tab moves from one to the next.
    pub fn in_window(mut self) -> TextInput {
        self.focus = self.focus.tab_index(0).tab_stop(true);
        self
    }

    /// For a key. Nobody who looks at the screen can read it.
    pub fn secret(mut self) -> TextInput {
        self.secret = true;
        self
    }

    fn shown(&self) -> String {
        match self.secret {
            true => DOT.repeat(self.text().len()),
            false => self.text().into(),
        }
    }

    /// Text from outside. A key has only letters of one byte, and what was copied often has a line break at its end.
    fn accept(&mut self, range: Option<Range<usize>>, text: &str, cx: &mut Context<Self>) {
        if self.secret {
            let text: String = text.chars().filter(char::is_ascii_graphic).collect();
            self.edit.insert(range, &text);
        } else {
            self.edit.insert(range, text);
        }
        self.changed(cx);
    }

    pub fn set_placeholder(&mut self, placeholder: impl Into<SharedString>) {
        self.placeholder = placeholder.into();
    }

    #[cfg(test)]
    pub fn placeholder(&self) -> &str {
        &self.placeholder
    }

    pub fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    pub fn text(&self) -> &str {
        self.edit.text()
    }

    pub fn set_theme(&mut self, theme: &Theme, cx: &mut Context<Self>) {
        self.theme = *theme;
        cx.notify();
    }

    /// An input method has not finished yet.
    pub fn is_composing(&self) -> bool {
        self.edit.unfinished().is_some()
    }

    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.edit.take();
        self.edit.insert(None, text);
        self.changed(cx);
    }

    /// Forgets the text, and that it was ever there.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.edit.take();
        self.changed(cx);
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        cx.emit(TextEvent::Changed);
        cx.notify();
    }

    /// Keys arrive here only after an input method had its chance and handed them back.
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = event.keystroke.modifiers;
        // The key for commands, and the one that moves by words. Control with Alt types letters on many keyboards for Windows.
        let (main, by_word) = if MAC {
            (keys.platform, keys.alt)
        } else {
            let control = keys.control && !keys.alt;
            (control, control)
        };
        let by = if MAC && main {
            By::Everything
        } else if by_word {
            By::Word
        } else {
            By::Character
        };
        let unfinished = self.edit.unfinished().is_some();
        match event.keystroke.key.as_str() {
            "left" => self.go(Way::Back, by, keys.shift),
            "right" => self.go(Way::Forward, by, keys.shift),
            "up" if MAC && main => self.edit.go(Way::Back, By::Everything, keys.shift),
            "down" if MAC && main => self.edit.go(Way::Forward, By::Everything, keys.shift),
            "up" => self.go_to_row(Way::Back, keys.shift),
            "down" => self.go_to_row(Way::Forward, keys.shift),
            "home" if main => self.edit.go(Way::Back, By::Everything, keys.shift),
            "end" if main => self.edit.go(Way::Forward, By::Everything, keys.shift),
            "home" => self.go(Way::Back, By::Everything, keys.shift),
            "end" => self.go(Way::Forward, By::Everything, keys.shift),
            "backspace" => self.delete(Way::Back, by, cx),
            "delete" => self.delete(Way::Forward, by, cx),
            "escape" if unfinished => self.delete(Way::Back, By::Everything, cx),
            "enter" if unfinished => self.edit.finish(),
            "enter" if keys.shift || keys.alt => self.accept(None, "\n", cx),
            "enter" => self.submit(cx),
            "a" if main => self.edit.select(0..self.text().len()),
            "c" if main => {
                self.copy(cx);
            }
            "x" if main => {
                if self.copy(cx) {
                    self.delete(Way::Back, By::Character, cx);
                }
            }
            "v" if main => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    self.accept(None, &text, cx);
                }
            }
            "z" | "y" if main => {
                if keys.shift || event.keystroke.key == "y" {
                    self.edit.redo();
                } else {
                    self.edit.undo();
                }
                self.changed(cx);
            }
            "space" if MAC && main && keys.control => window.show_character_palette(),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// `Everything` means to the end of the row that the person sees.
    fn go(&mut self, way: Way, by: By, select: bool) {
        let Some(drawn) = self.drawn.as_ref().filter(|_| by == By::Everything) else {
            return self.edit.go(way, by, select);
        };
        let row = drawn.shaped.position(self.edit.caret()).y;
        let side = match way {
            Way::Back => px(0.0),
            Way::Forward => Pixels::MAX,
        };
        self.edit
            .go_to(drawn.shaped.place(point(side, row)), select);
    }

    /// Up from the first row leads to the start of the text, down from the last one to its end.
    fn go_to_row(&mut self, way: Way, select: bool) {
        let Some(drawn) = &self.drawn else { return };
        let (shaped, caret) = (&drawn.shaped, drawn.shaped.position(self.edit.caret()));
        let row = match way {
            Way::Back => caret.y - shaped.line_height,
            Way::Forward => caret.y + shaped.line_height,
        };
        if row < px(0.0) || row >= shaped.height() {
            self.edit.go(way, By::Everything, select);
        } else {
            self.edit.go_to(shaped.place(point(caret.x, row)), select);
        }
    }

    fn delete(&mut self, way: Way, by: By, cx: &mut Context<Self>) {
        self.edit.delete(way, by);
        self.changed(cx);
    }

    /// Whether there was anything to copy.
    fn copy(&self, cx: &mut Context<Self>) -> bool {
        if self.secret {
            return false;
        }
        let selected = &self.text()[self.edit.selection()];
        if !selected.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(selected.to_string()));
        }
        !selected.is_empty()
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if !self.text().trim().is_empty() {
            let text = self.edit.take();
            self.changed(cx);
            cx.emit(TextEvent::Submitted(text));
        }
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.prevent_default(); // selecting text does not drag the bar
        window.focus(&self.focus, cx);
        let Some(place) = self.place_under(event.position) else {
            return;
        };
        match event.click_count {
            1 => self.edit.go_to(place, event.modifiers.shift),
            2 => self.edit.select(self.edit.word_at(place)),
            _ => self.edit.select(0..self.text().len()),
        }
        cx.notify();
    }

    fn drag(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.dragging()
            && self.focus.is_focused(window)
            && let Some(place) = self.place_under(event.position)
        {
            self.edit.go_to(place, true);
            cx.notify();
        }
    }

    fn place_under(&self, pointer: Point<Pixels>) -> Option<usize> {
        let drawn = self.drawn.as_ref()?;
        Some(drawn.shaped.place(pointer - drawn.origin))
    }

    /// The system counts in UTF-16. A position inside a character counts as its start, one after the text as its end.
    fn byte(&self, utf16: usize) -> usize {
        let mut units = 0;
        for (byte, character) in self.text().char_indices() {
            units += character.len_utf16();
            if units > utf16 {
                return byte;
            }
        }
        self.text().len()
    }

    fn bytes(&self, utf16: &Range<usize>) -> Range<usize> {
        self.byte(utf16.start)..self.byte(utf16.end)
    }

    fn utf16(&self, bytes: &Range<usize>) -> Range<usize> {
        let count = |end: usize| self.text()[..end].encode_utf16().count();
        count(bytes.start)..count(bytes.end)
    }

    fn shape(&self, style: &TextStyle, width: Pixels, window: &Window) -> Shaped {
        let (text, color): (SharedString, Rgba) = if self.text().is_empty() {
            (self.placeholder.clone(), self.theme.muted)
        } else {
            (self.shown().into(), self.theme.text)
        };
        let color = Hsla::from(color);
        let unfinished = self.edit.unfinished().unwrap_or(0..0);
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
        let size = style.font_size.to_pixels(window.rem_size());
        let lines = window
            .text_system()
            .shape_text(text, size, &runs, Some(width - CARET), None);
        Shaped {
            // It fails only if a font cannot be drawn. The text is still there and can be submitted.
            lines: lines.map(|lines| lines.into_vec()).unwrap_or_default(),
            line_height: style.line_height_in_pixels(window.rem_size()),
            letter: if self.secret && !self.text().is_empty() {
                DOT.len()
            } else {
                1
            },
        }
    }
}

struct Drawn {
    shaped: Shaped,
    /// Where the first line begins, which may be above the field.
    origin: Point<Pixels>,
}

/// The text in lines, each of which may wrap into several rows.
struct Shaped {
    lines: Vec<WrappedLine>,
    line_height: Pixels,
    /// How many bytes stand on the screen for one of the text. More than one only for dots.
    letter: usize,
}

impl Shaped {
    fn height(&self) -> Pixels {
        let rows = |line: &WrappedLine| line.wrap_boundaries().len() + 1;
        self.line_height * self.lines.iter().map(rows).sum::<usize>().max(1) as f32
    }

    /// Each line with the byte it begins at and how far down it is.
    fn lines(&self) -> impl Iterator<Item = (usize, Pixels, &WrappedLine)> {
        let mut next = (0, px(0.0));
        self.lines.iter().map(move |line| {
            let (start, top) = next;
            next.0 += line.len() + 1; // the line break
            next.1 += line.size(self.line_height).height;
            (start, top, line)
        })
    }

    /// The top left corner of the caret at this byte.
    fn position(&self, byte: usize) -> Point<Pixels> {
        let byte = byte * self.letter;
        let line = self.lines().take_while(|(start, ..)| *start <= byte).last();
        let position = line.and_then(|(start, top, line)| {
            let inside = (byte - start).min(line.len());
            let position = line.position_for_index(inside, self.line_height)?;
            Some(point(position.x, position.y + top))
        });
        position.unwrap_or_default()
    }

    /// The byte nearest to this point. Above, below and beside the text count as its first or last place there.
    fn place(&self, at: Point<Pixels>) -> usize {
        let y = at.y.max(px(0.0)).min(self.height() - px(1.0));
        let line = self.lines().take_while(|(_, top, _)| *top <= y).last();
        line.map_or(0, |(start, top, line)| {
            let inside = point(at.x.max(px(0.0)), y - top);
            let place = line.closest_index_for_position(inside, self.line_height);
            (start + place.unwrap_or_else(|nearest| nearest)) / self.letter
        })
    }
}

/// The text, its selection and the caret.
struct Field(Entity<TextInput>);

impl Element for Field {
    type RequestLayoutState = TextStyle;
    type PrepaintState = Option<Drawn>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, TextStyle) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        let (input, text_style) = (self.0.clone(), window.text_style());
        let measured = text_style.clone();
        let id = window.request_measured_layout(style, move |known, available, window, cx| {
            let width = known.width.unwrap_or(match available.width {
                AvailableSpace::Definite(width) => width,
                _ => crate::place::WIDTH,
            });
            let shaped = input.read(cx).shape(&text_style, width, window);
            let most = shaped.line_height * MOST_LINES;
            size(width, shaped.height().min(most))
        });
        (id, measured)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        style: &mut TextStyle,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Drawn> {
        self.0.update(cx, |input, _| {
            let shaped = input.shape(style, bounds.size.width, window);
            // The caret always stays in view.
            let caret = shaped.position(input.edit.caret()).y;
            let lowest = caret + shaped.line_height - bounds.size.height;
            let end = (shaped.height() - bounds.size.height).max(px(0.0));
            input.scroll = input.scroll.max(lowest).min(caret).min(end).max(px(0.0));
            let origin = bounds.origin - point(px(0.0), input.scroll);
            Some(Drawn { shaped, origin })
        })
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut TextStyle,
        drawn: &mut Option<Drawn>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(Drawn { shaped, origin }) = drawn.take() else {
            return;
        };
        let input = self.0.read(cx);
        let (theme, focus) = (input.theme, input.focus.clone());
        let selection = input.edit.selection();
        window.handle_input(&focus, ElementInputHandler::new(bounds, self.0.clone()), cx);

        let height = shaped.line_height;
        let (from, to) = (
            shaped.position(selection.start),
            shaped.position(selection.end),
        );
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let mut top = from.y;
            while !selection.is_empty() && top <= to.y {
                let left = if top == from.y { from.x } else { px(0.0) };
                let right = if top < to.y { bounds.size.width } else { to.x };
                let row = Bounds::new(
                    origin + point(left, top),
                    size((right - left).max(CARET), height),
                );
                window.paint_quad(fill(row, theme.selection));
                top += height;
            }
            for (_, top, line) in shaped.lines() {
                let start = origin + point(px(0.0), top);
                let _ = line.paint(start, height, TextAlign::Left, None, window, cx);
            }
            if selection.is_empty() && focus.is_focused(window) && window.is_window_active() {
                let caret = Bounds::new(
                    origin + from + point(px(0.0), px(2.0)),
                    size(CARET, height - px(4.0)),
                );
                window.paint_quad(fill(caret, theme.text));
            }
        });
        self.0.update(cx, |input, _| {
            input.drawn = Some(Drawn { shaped, origin });
        });
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        if self.secret {
            return None;
        }
        let range = self.bytes(&range);
        *adjusted = Some(self.utf16(&range));
        self.text().get(range).map(String::from)
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let selection = self.edit.selection();
        Some(UTF16Selection {
            reversed: !selection.is_empty() && self.edit.caret() == selection.start,
            range: self.utf16(&selection),
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.edit.unfinished().map(|range| self.utf16(&range))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.edit.finish();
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
            let range = range.map(|range| self.bytes(&range));
            self.accept(range, text, cx);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.secret {
            return;
        }
        let range = range.map(|range| self.bytes(&range));
        // `selected` counts in UTF-16 from the start of the new text.
        let byte = |units: usize| {
            let mut left = units;
            let inside = text.char_indices().find(|(_, c)| {
                let fits = c.len_utf16() <= left;
                left = left.saturating_sub(c.len_utf16());
                !fits
            });
            inside.map_or(text.len(), |(byte, _)| byte)
        };
        let selected = selected.map(|range| byte(range.start)..byte(range.end));
        self.edit.insert_unfinished(range, text, selected);
        self.changed(cx);
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let drawn = self.drawn.as_ref()?;
        let range = self.bytes(&range);
        let (from, to) = (
            drawn.shaped.position(range.start),
            drawn.shaped.position(range.end),
        );
        let width = if from.y == to.y { to.x - from.x } else { CARET };
        Some(Bounds::new(
            drawn.origin + from,
            size(width, drawn.shaped.line_height),
        ))
    }

    fn character_index_for_point(
        &mut self,
        pointer: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let place = self.place_under(pointer)?;
        Some(self.utf16(&(0..place)).end)
    }
}

impl Render for TextInput {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let role = match self.secret {
            true => Role::PasswordInput,
            false => Role::TextInput,
        };
        div()
            .id("command")
            .role(role)
            .aria_label(self.placeholder.clone())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_mouse_move(cx.listener(Self::drag))
            .cursor(CursorStyle::IBeam)
            .w_full()
            .child(Field(cx.entity()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AnyWindowHandle, TestAppContext, WindowHandle};
    use std::cell::RefCell;
    use std::rc::Rc;

    struct Desk {
        window: WindowHandle<TextInput>,
        input: Entity<TextInput>,
        submitted: Rc<RefCell<Vec<String>>>,
    }

    impl Desk {
        fn new(cx: &mut TestAppContext) -> Desk {
            let window = cx.add_window(|window, cx| {
                let input = TextInput::new("Type here", &Theme::new(false, None), cx);
                window.focus(input.focus(), cx);
                input
            });
            let input = window.root(cx).unwrap();
            let submitted = Rc::new(RefCell::new(Vec::new()));
            let seen = submitted.clone();
            cx.update(|cx| {
                cx.subscribe(&input, move |_, event: &TextEvent, _| {
                    if let TextEvent::Submitted(text) = event {
                        seen.borrow_mut().push(text.clone());
                    }
                })
                .detach();
            });
            cx.run_until_parked();
            Desk {
                window,
                input,
                submitted,
            }
        }

        fn any(&self) -> AnyWindowHandle {
            self.window.into()
        }

        /// The text, and what is selected in it.
        fn state(&self, cx: &TestAppContext) -> (String, Range<usize>) {
            self.input.read_with(cx, |input, _| {
                (input.text().to_string(), input.edit.selection())
            })
        }

        fn text(&self, cx: &TestAppContext) -> String {
            self.state(cx).0
        }

        /// What an input method does while a person is still choosing.
        fn mark(&self, text: &str, selected: Option<Range<usize>>, cx: &mut TestAppContext) {
            let done = self.window.update(cx, |input, window, cx| {
                input.replace_and_mark_text_in_range(None, text, selected, window, cx);
            });
            done.unwrap();
        }

        fn insert(&self, range: Option<Range<usize>>, text: &str, cx: &mut TestAppContext) {
            let done = self.window.update(cx, |input, window, cx| {
                input.replace_text_in_range(range, text, window, cx);
            });
            done.unwrap();
        }

        fn keys(&self, keys: &str, cx: &mut TestAppContext) {
            // The tests name the keys of macOS.
            let keys = if MAC {
                keys.to_string()
            } else {
                keys.replace("cmd-left", "home")
                    .replace("cmd-right", "end")
                    .replace("alt-", "ctrl-")
                    .replace("cmd-", "ctrl-")
            };
            cx.simulate_keystrokes(self.any(), &keys);
        }
    }

    #[gpui::test]
    fn characters_arrive_once(cx: &mut TestAppContext) {
        for text in ["é", "ü", "你好", "👍🏽"] {
            let desk = Desk::new(cx);
            cx.simulate_input(desk.any(), text);
            assert_eq!(desk.text(cx), text);
        }
    }

    #[gpui::test]
    fn holding_a_key_and_choosing_an_accent_replaces_the_letter(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.insert(None, "👍e", cx);
        // The system counts in UTF-16, where the emoji before the letter has the length 2.
        desk.insert(Some(2..3), "é", cx);
        assert_eq!(desk.text(cx), "👍é");
    }

    #[gpui::test]
    fn an_input_method_selects_in_its_own_counting(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.insert(None, "a", cx);
        desk.mark("👍b", Some(2..3), cx);
        assert_eq!(desk.state(cx), ("a👍b".into(), 5..6));
    }

    #[gpui::test]
    fn return_submits_the_words_and_empties_the_field(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        cx.simulate_input(desk.any(), "open é👍🏽");
        desk.keys("enter", cx);
        assert_eq!(*desk.submitted.borrow(), ["open é👍🏽"]);
        assert_eq!(desk.text(cx), "");
        // Nothing typed, nothing to submit.
        cx.simulate_input(desk.any(), "  ");
        desk.keys("enter", cx);
        assert_eq!(desk.submitted.borrow().len(), 1);
    }

    #[gpui::test]
    fn return_first_accepts_an_unfinished_text(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.mark("´", None, cx);
        desk.keys("enter", cx);
        assert!(desk.submitted.borrow().is_empty());
        assert_eq!(desk.text(cx), "´");
        desk.keys("enter", cx);
        assert_eq!(*desk.submitted.borrow(), ["´"]);
    }

    #[gpui::test]
    fn escape_and_backspace_end_an_unfinished_text(cx: &mut TestAppContext) {
        for key in ["escape", "backspace"] {
            let desk = Desk::new(cx);
            desk.insert(None, "a", cx);
            desk.mark("´", None, cx);
            desk.keys(key, cx);
            assert_eq!(desk.text(cx), "a", "{key}");
        }
    }

    #[gpui::test]
    fn backspace_works_while_shift_is_still_down(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        cx.simulate_input(desk.any(), "ABC");
        desk.keys("shift-backspace", cx);
        assert_eq!(desk.text(cx), "AB");
    }

    #[gpui::test]
    fn the_usual_keys_do_the_usual_things(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        cx.simulate_input(desk.any(), "open the mail");
        for (keys, text, selected) in [
            ("alt-left", "open the mail", 9..9),
            ("left", "open the mail", 8..8),
            ("shift-alt-left", "open the mail", 5..8),
            ("backspace", "open  mail", 5..5),
            ("delete", "open mail", 5..5),
            ("cmd-z", "open  mail", 5..5),
            ("cmd-shift-z", "open mail", 5..5),
            ("cmd-right", "open mail", 9..9),
            ("alt-backspace", "open ", 5..5),
            ("cmd-a", "open ", 0..5),
            ("right", "open ", 5..5),
            ("cmd-left", "open ", 0..0),
            ("shift-enter", "\nopen ", 1..1),
            ("cmd-backspace", "open ", 0..0),
            ("shift-down", "open ", 0..5),
        ] {
            desk.keys(keys, cx);
            assert_eq!(desk.state(cx), (text.into(), selected), "{keys}");
        }
    }

    #[gpui::test]
    fn copies_cuts_and_pastes(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        cx.simulate_input(desk.any(), "one two");
        desk.keys("shift-alt-left cmd-c cmd-right cmd-v", cx);
        assert_eq!(desk.text(cx), "one twotwo");
        desk.keys("cmd-a cmd-x", cx);
        assert_eq!(desk.text(cx), "");
        desk.keys("cmd-v cmd-v", cx);
        assert_eq!(desk.text(cx), "one twotwoone twotwo");
        // Without a selection, nothing on the clipboard is lost.
        desk.keys("cmd-c cmd-x", cx);
        let clipboard = cx.update(|cx| cx.read_from_clipboard()).unwrap();
        assert_eq!(clipboard.text().as_deref(), Some("one twotwo"));
    }

    #[gpui::test]
    fn a_secret_is_never_shown_and_never_copied(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.input.update(cx, |input, _| input.secret = true);
        cx.write_to_clipboard(ClipboardItem::new_string(" a-key\n".into()));
        desk.keys("cmd-v", cx);
        assert_eq!(desk.text(cx), "a-key", "nothing around it");
        let shown = desk.input.read_with(cx, |input, _| input.shown());
        assert_eq!(shown, "•••••");
        desk.keys("cmd-a cmd-c cmd-x", cx);
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some(" a-key\n"), "as it was before");
        assert_eq!(desk.text(cx), "a-key");
        let read = desk.window.update(cx, |input, window, cx| {
            input.text_for_range(0..5, &mut None, window, cx)
        });
        assert_eq!(read.unwrap(), None);
        desk.keys("cmd-right left left x shift-enter", cx);
        assert_eq!(desk.text(cx), "a-kxey");
        desk.mark("ä", None, cx);
        assert_eq!(desk.text(cx), "a-kxey", "no key has such letters");
    }

    #[gpui::test]
    fn up_and_down_move_between_lines(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        cx.simulate_input(desk.any(), "one");
        desk.keys("shift-enter", cx);
        cx.simulate_input(desk.any(), "three");
        desk.keys("up", cx);
        assert_eq!(desk.state(cx).1, 3..3);
        desk.keys("up", cx);
        assert_eq!(desk.state(cx).1, 0..0);
        desk.keys("down", cx);
        assert_eq!(desk.state(cx).1, 4..4);
        desk.keys("down", cx);
        assert_eq!(desk.state(cx).1, 9..9);
    }

    #[gpui::test]
    fn cleared_text_does_not_come_back(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        cx.simulate_input(desk.any(), "delete the draft");
        desk.input.update(cx, |input, cx| input.clear(cx));
        desk.keys("cmd-z", cx);
        assert_eq!(desk.text(cx), "");
    }
}
