//! The window of the editor for pictures. It shows the picture, takes the mouse and the keyboard, and hears orders. Whatever changes
//! the picture is an [`Order`](openctrl_core::editor::Order) for the editor in `openctrl-picture`, so a button, a key and a sentence
//! always do the same.
//!
//! - `orders.rs` carries out orders, whoever gives them, `hear.rs` those that were said, and `steps.rs` says what of it is one step
//!   when it is taken back.
//! - `desk.rs` and `mouse.rs` are the picture in the middle, `draw.rs` draws it away from the UI thread.
//! - `rows.rs` says what stands in the settings on the right, `panel.rs` draws that.
//! - `host.rs` is what the window leaves to the app, and `known.rs` what the app may know about it.

mod art;
mod brought;
mod color;
mod desk;
mod draw;
mod fields;
mod hear;
mod host;
mod icon;
mod keys;
mod known;
mod lining;
mod list;
mod mouse;
mod orders;
mod panel;
mod ready;
mod rows;
mod steps;
mod strip;
mod styles;
#[cfg(test)]
pub mod tests;
mod title;
mod tools;
mod view;
mod words;
mod work;

pub(crate) use draw::for_the_screen;
pub use hear::Author;
pub use host::{Another, Answer, Brought, Host, KeptStyle, LastPicture, OwnPicture};
pub(crate) use icon::Sign;
pub(crate) use keys::main_key;
pub use work::{ToWorkOn, is_the_same};

use crate::home::{Changed, Preferences};
use crate::theme::Theme;
use crate::window_bar;
use draw::Drawing;
use fields::Fields;
use futures::FutureExt;
use futures::future::Shared;
use gpui::{
    App, AppContext, Context, DisplayId, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Render, Styled, Subscription, Task, Window, WindowHandle, div,
};
use hear::{Asked, Chosen, Later, Missing};
use mouse::Mouse;
use openctrl_core::editor::{Order, Tool};
use openctrl_picture::{Editor, Layout, Letters, Painter, Sheet};
use rows::Ways;
use std::rc::Rc;
use strip::Small;
use styles::Kept;
use title::State;
use view::{Placed, Room, View};
use words::Typing;
use work::Work;

const MAC: bool = cfg!(target_os = "macos");

/// The parts around the desk, in points.
const TITLE: f32 = window_bar::BAR;
const TOOLS: f32 = 148.0;
const PANEL: f32 = 292.0;
const STRIP: f32 = 124.0;

/// The fonts, which take a moment to load. The picture can be seen before, and the words on it come as soon as they are there. Nothing
/// if they could not be loaded.
pub type Fonts = Shared<Task<Option<Letters>>>;

pub struct PhotoWindow {
    work: Box<dyn Work>,
    host: Rc<dyn Host>,
    fonts: Fonts,
    /// Without any font until those are there.
    letters: Letters,
    has_letters: bool,
    /// Only says how large the finished picture is. The others draw.
    painter: Painter,
    preferences: Entity<Preferences>,
    theme: Theme,
    screen: Entity<Drawing>,
    /// The small picture of an effect.
    preview: Entity<Drawing>,
    view: View,
    ways: Ways,
    mouse: Mouse,
    /// What is changed bit by bit at the moment, such as the label of a slider.
    series: Option<&'static str>,
    /// How many steps there were before the sentence that is carried out, or that waits for something.
    sentence: Option<usize>,
    asked: Option<Asked>,
    /// What was said after the order that had to ask.
    waiting: Later,
    /// Another picture is on its way, which the app brings. What was said after it waits for that.
    brings: Option<Task<()>>,
    /// The person chooses a file with another picture. Nothing waits for that, because it takes them as long as they like.
    chooses: Option<Task<()>>,
    missing: Option<Missing>,
    /// The last sentence, as long as nobody gave a number for it.
    said: Vec<Order>,
    chosen: Option<Chosen>,
    typing: Option<Typing>,
    fields: Fields,
    state: State,
    last: Vec<Small>,
    kept: Kept,
    own_pictures: Vec<OwnPicture>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

/// Opens the editor with this picture, on this display or else on the first one.
pub fn open(
    picture: ToWorkOn,
    fonts: Fonts,
    host: Rc<dyn Host>,
    preferences: Entity<Preferences>,
    display: Option<DisplayId>,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<PhotoWindow>>> {
    let options = window_bar::options("openctrl picture", display, cx);
    cx.open_window(options, move |window, cx| {
        let work = ready_to_work(picture, Letters::none());
        cx.new(|cx| PhotoWindow::new(work, fonts, host, preferences, window, cx))
    })
}

fn ready_to_work(picture: ToWorkOn, letters: Letters) -> Box<dyn Work> {
    let mut editor = Editor::new(picture.sheet, letters);
    if let Some(original) = picture.original {
        editor.know_original(original);
    }
    Box::new(Box::new(editor))
}

/// It knows the pictures of the person, so what it draws is the same on the screen and in the file.
pub fn painter(letters: Letters, own: &[OwnPicture]) -> Painter {
    let mut painter = Painter::new(letters);
    for OwnPicture { name, picture } in own {
        painter.keep_symbol(name, picture.clone());
    }
    painter
}

impl PhotoWindow {
    fn new(
        work: Box<dyn Work>,
        fonts: Fonts,
        host: Rc<dyn Host>,
        preferences: Entity<Preferences>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> PhotoWindow {
        let theme = preferences.read(cx).theme(window);
        let letters = Letters::none();
        let drawing = |cx: &mut Context<Self>| {
            let painter = Painter::new(letters.clone());
            cx.new(|cx| Drawing::new(painter, cx))
        };
        let (screen, preview) = (drawing(cx), drawing(cx));
        let focus = cx.focus_handle().tab_stop(true);
        window.focus(&focus, cx);
        let subscriptions = vec![
            cx.observe(&screen, |_, _, cx| cx.notify()),
            cx.observe(&preview, |_, _, cx| cx.notify()),
            cx.subscribe_in(&preferences, window, |this, _, _: &Changed, window, cx| {
                this.follow(window, cx);
            }),
            cx.observe_window_appearance(window, |this, window, cx| this.follow(window, cx)),
            cx.on_release(|this, cx| {
                strip::drop_all(&mut this.last, cx);
                this.host.closed(this.sheet_to_keep());
            }),
        ];
        let mut editor = PhotoWindow {
            painter: Painter::new(letters.clone()),
            fields: Fields::new(&theme, window, cx),
            kept: Kept::new(&host.own_styles()),
            own_pictures: Vec::new(),
            work,
            host,
            fonts: fonts.clone(),
            letters,
            has_letters: false,
            preferences,
            theme,
            screen,
            preview,
            view: View::default(),
            ways: Ways::default(),
            mouse: Mouse::Free,
            series: None,
            sentence: None,
            asked: None,
            waiting: Later::default(),
            brings: None,
            chooses: None,
            missing: None,
            said: Vec::new(),
            chosen: None,
            typing: None,
            state: State::default(),
            last: Vec::new(),
            focus,
            _subscriptions: subscriptions,
        };
        editor.look_again(cx);
        match fonts.clone().now_or_never() {
            Some(letters) => editor.use_letters(letters, cx),
            None => cx
                .spawn(async move |this, cx| {
                    let letters = fonts.await;
                    let _ = this.update(cx, |this, cx| this.use_letters(letters, cx));
                })
                .detach(),
        }
        editor
    }

    /// The fonts are there. The app calls it, too, before it gives an order to a window that may still wait for them.
    pub fn use_letters(&mut self, letters: Option<Letters>, cx: &mut Context<Self>) {
        let Some(letters) = letters.filter(|_| !self.has_letters) else {
            return;
        };
        self.has_letters = true;
        self.letters = letters.clone();
        self.work.use_letters(letters);
        self.use_painters(cx);
        cx.notify();
    }

    /// For everything that draws: it has the fonts and the pictures of the person.
    fn use_painters(&mut self, cx: &mut Context<Self>) {
        let painter = || painter(self.letters.clone(), &self.own_pictures);
        self.painter = painter();
        for drawing in [&self.screen, &self.preview] {
            let painter = painter();
            drawing.update(cx, |drawing, cx| drawing.use_painter(painter, cx));
        }
    }

    /// The same for the background, as soon as the fonts are there.
    fn painter_to_come(&self) -> impl Future<Output = Painter> + use<> {
        let (fonts, own) = (self.fonts.clone(), self.own_pictures.clone());
        async move { painter(fonts.await.unwrap_or_else(Letters::none), &own) }
    }

    /// Another picture in the same window. The app gets the one before as if its window was closed.
    pub fn show(
        &mut self,
        picture: ToWorkOn,
        host: Rc<dyn Host>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.end_typing(window, cx);
        self.host.closed(self.work.sheet().clone());
        self.host = host;
        let tool = self.work.tool();
        self.work = ready_to_work(picture, self.letters.clone());
        self.work.carry_out(&Order::Take(tool));
        self.show_work(cx);
    }

    /// A picture that was not shown before.
    fn show_work(&mut self, cx: &mut Context<Self>) {
        // It snaps and has a grid as the buttons of the window say.
        self.work.carry_out(&Order::Snap(self.ways.snap));
        self.work.carry_out(&Order::Grid(self.ways.grid));
        self.view.show_all();
        self.mouse = Mouse::Free;
        (self.series, self.brings, self.chooses) = (None, None, None);
        self.ask_no_more();
        self.ways.all_at_once = None;
        self.state = State::default();
        self.look_again(cx);
    }

    /// The library has changed, or the own pictures, or the styles.
    pub fn look_again(&mut self, cx: &mut Context<Self>) {
        strip::drop_all(&mut self.last, cx);
        self.last = strip::small_pictures(self.host.last_pictures());
        let styles = self.host.own_styles();
        self.kept.follow(&styles);
        self.work.know_own_styles(styles);
        let own = self.host.own_pictures();
        for OwnPicture { name, picture } in &own {
            self.work.know_picture(name, picture.clone());
        }
        // Everything is drawn once more with new ones, and a large picture takes its time.
        let are_known = own
            .iter()
            .all(|new| self.own_pictures.iter().any(|old| old.is(new)));
        self.own_pictures = own;
        if !are_known {
            self.use_painters(cx);
        }
        self.show_what_is_set(cx);
    }

    /// As it is now, with all its marks.
    pub fn sheet(&self) -> &Sheet {
        self.work.sheet()
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.theme = self.preferences.read(cx).theme(window);
        self.fields.set_theme(&self.theme, cx);
        cx.notify();
    }

    fn is_dark(&self) -> bool {
        self.theme.is_dark()
    }

    /// Which tool the person sees as the chosen one. A style of their own belongs to another tool, but they are in "My styles".
    fn shown_tool(&self) -> Tool {
        match self.ways.my_styles {
            true => Tool::MyStyles,
            false => self.work.tool(),
        }
    }

    fn room(&self, window: &Window) -> Room {
        let all = window.viewport_size();
        Room {
            width: (f32::from(all.width) - TOOLS - PANEL).max(1.0),
            height: (f32::from(all.height) - TITLE - STRIP).max(1.0),
            scale: window.scale_factor(),
        }
    }

    fn layout(&self) -> Layout {
        self.painter.layout(self.work.sheet())
    }

    fn placed(&self, window: &Window) -> Placed {
        let room = self.room(window);
        self.view
            .placed(&room, &self.layout(), self.work.sheet().scale)
    }
}

impl Render for PhotoWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let placed = self.placed(window);
        let sheet = self.work.sheet();
        self.screen.update(cx, |screen, cx| {
            screen.want(sheet, &draw::View::of(&placed), cx);
        });
        let theme = self.theme;
        let middle = div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(self.tools(cx))
            .child(self.desk(&placed, window, cx))
            .child(self.panel(window, cx));
        div()
            .id("editor")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.surface)
            .text_color(theme.text)
            .child(self.title_bar(window, cx))
            .child(middle)
            .child(self.strip(cx))
    }
}
