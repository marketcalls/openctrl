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

pub use host::{Another, Answer, Brought, Host, KeptStyle, LastPicture};

use crate::home::{Changed, Preferences};
use crate::theme::Theme;
use draw::Drawing;
use fields::Fields;
use gpui::{
    App, AppContext, Bounds, Context, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Render, Styled, Subscription, Task, TitlebarOptions, Window, WindowBounds,
    WindowHandle, WindowOptions, div, point, px, size,
};
use hear::Asked;
use mouse::Mouse;
use openctrl_core::editor::{Order, Tool};
use openctrl_picture::{Editor, Layout, Letters, Painter, Pixmap, Sheet};
use rows::Ways;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use strip::Small;
use styles::Kept;
use title::State;
use view::{Placed, Room, View};
use words::Typing;
use work::Work;

const MAC: bool = cfg!(target_os = "macos");

/// As the design shows it, or as much of it as fits on the display.
const WIDTH: f32 = 1440.0;
const HEIGHT: f32 = 900.0;
const LEAST_WIDTH: f32 = 900.0;
const LEAST_HEIGHT: f32 = 600.0;

/// The parts around the desk, in points.
const TITLE: f32 = 52.0;
const TOOLS: f32 = 148.0;
const PANEL: f32 = 292.0;
const STRIP: f32 = 124.0;

pub struct PhotoWindow {
    work: Box<dyn Work>,
    host: Rc<dyn Host>,
    letters: Letters,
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
    /// How many steps there were before the sentence that is carried out.
    sentence: usize,
    asked: Option<Asked>,
    /// What was said after the order that had to ask.
    waiting: VecDeque<Order>,
    typing: Option<Typing>,
    fields: Fields,
    state: State,
    last: Vec<Small>,
    kept: Kept,
    /// Of the pictures of the person, and those that the app has read already.
    own_names: Vec<String>,
    own_pictures: HashMap<String, Arc<Pixmap>>,
    /// As long as the app looks for another picture to put beside this one.
    brings: Option<Task<()>>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

/// Opens the editor with this picture. `letters` are the fonts, which take a moment to load, so the app keeps them.
pub fn open(
    sheet: Sheet,
    letters: Letters,
    host: Rc<dyn Host>,
    preferences: Entity<Preferences>,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<PhotoWindow>>> {
    let work = ready_to_work(sheet, &letters, &Ways::default());
    let options = window_options(cx);
    cx.open_window(options, move |window, cx| {
        cx.new(|cx| PhotoWindow::new(work, letters, host, preferences, window, cx))
    })
}

/// An editor that snaps and has a grid as the buttons of the window say.
fn ready_to_work(sheet: Sheet, letters: &Letters, ways: &Ways) -> Box<dyn Work> {
    let mut editor = Editor::new(sheet, letters.clone());
    editor.carry_out(&Order::Snap(ways.snap));
    editor.carry_out(&Order::Grid(ways.grid));
    Box::new(Box::new(editor))
}

fn window_options(cx: &App) -> WindowOptions {
    let room = cx.primary_display().map(|display| display.bounds().size);
    let side = |wanted: f32, least: f32, room: Option<gpui::Pixels>| {
        let most = room.map_or(wanted, |room| f32::from(room) - 80.0);
        px(wanted.min(most).max(least))
    };
    let size_of_it = size(
        side(WIDTH, LEAST_WIDTH, room.map(|room| room.width)),
        side(HEIGHT, LEAST_HEIGHT, room.map(|room| room.height)),
    );
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None, size_of_it, cx,
        ))),
        titlebar: Some(TitlebarOptions {
            title: Some("openctrl picture".into()),
            appears_transparent: true, // the bar of the editor is the title bar
            traffic_light_position: Some(point(px(18.0), px(19.0))),
        }),
        window_min_size: Some(size(px(LEAST_WIDTH), px(LEAST_HEIGHT))),
        ..Default::default()
    }
}

impl PhotoWindow {
    fn new(
        work: Box<dyn Work>,
        letters: Letters,
        host: Rc<dyn Host>,
        preferences: Entity<Preferences>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> PhotoWindow {
        let theme = preferences.read(cx).theme(window);
        let drawing = |cx: &mut Context<Self>| cx.new(|cx| Drawing::new(letters.clone(), cx));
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
            own_names: Vec::new(),
            own_pictures: HashMap::new(),
            brings: None,
            work,
            host,
            letters,
            preferences,
            theme,
            screen,
            preview,
            view: View::default(),
            ways: Ways::default(),
            mouse: Mouse::Free,
            series: None,
            sentence: 0,
            asked: None,
            waiting: VecDeque::new(),
            typing: None,
            state: State::default(),
            last: Vec::new(),
            focus,
            _subscriptions: subscriptions,
        };
        editor.look_again(cx);
        editor
    }

    /// Another picture in the same window. The app gets the one before as if its window was closed.
    pub fn show(&mut self, sheet: Sheet, window: &mut Window, cx: &mut Context<Self>) {
        self.end_typing(window, cx);
        self.host.closed(self.work.sheet().clone());
        let work = ready_to_work(sheet, &self.letters, &self.ways);
        self.show_work(work, cx);
    }

    fn show_work(&mut self, work: Box<dyn Work>, cx: &mut Context<Self>) {
        let tool = self.work.tool();
        self.work = work;
        self.work.carry_out(&Order::Take(tool));
        self.view.show_all();
        self.mouse = Mouse::Free;
        (self.series, self.brings) = (None, None);
        self.ask_no_more();
        self.ways.all_at_once = None;
        self.state = State::default();
        self.look_again(cx);
    }

    /// The library has changed, or the own pictures, or the styles.
    pub fn look_again(&mut self, cx: &mut Context<Self>) {
        strip::drop_all(&mut self.last, cx);
        self.last = strip::small_pictures(self.host.last_pictures());
        self.work.know_own_styles(self.host.own_styles());
        self.know_own_pictures(cx);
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
        self.theme.desk == Theme::new(true, None).desk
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
        let (placed, layout) = (self.placed(window), self.layout());
        let sheet = self.work.sheet();
        self.screen.update(cx, |screen, cx| {
            screen.want(sheet, placed.zoom, (layout.width, layout.height), cx);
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
