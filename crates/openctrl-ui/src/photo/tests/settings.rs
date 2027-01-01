//! The tools, the settings on the right, the list, the last pictures and the styles of the person.

use super::*;
use crate::photo::host::{KeptStyle, LastPicture};
use openctrl_core::editor::{
    Amount, Color, EdgeForm, Effect, Form, OwnStyle, Setting, ShadowSetting, Sides, Tip, Which,
};
use openctrl_picture::{Pixmap, Style};
use std::sync::Arc;

fn set(setting: Setting) -> Order {
    Order::Set {
        which: Which::Chosen,
        settings: vec![setting],
    }
}

#[gpui::test]
fn every_tool_can_be_taken_and_shows_its_settings(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    for tool in Tool::ALL {
        desk.click(tool.name(), cx);
        assert_eq!(desk.orders(), [Order::Take(tool)]);
        assert_eq!(desk.read(cx, PhotoWindow::shown_tool), tool);
    }
}

#[gpui::test]
fn a_press_changes_one_setting(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Arrow, cx);
    for (button, setting) in [
        ("Color: Green", Setting::Color(Color::GREEN)),
        ("Start: Dot", Setting::Start(Tip::Dot)),
        ("Curved", Setting::Curved(true)),
        ("Shadow", Setting::Shadow(ShadowSetting::On(false))),
    ] {
        desk.click(button, cx);
        assert_eq!(desk.orders(), [set(setting)]);
    }
    desk.take(Tool::Shape, cx);
    desk.click("Edge: None", cx);
    assert_eq!(desk.orders(), [set(Setting::Edge(None))]);
    desk.click("Full blue box", cx);
    let [Order::Set { settings, .. }] = &desk.orders()[..] else {
        panic!("one order");
    };
    assert!(settings.contains(&Setting::Inside(Some(Color::BLUE))));
    assert!(settings.contains(&Setting::Form(Form::Box)));
}

#[gpui::test]
fn a_slider_that_is_pulled_is_one_step_to_take_back(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Arrow, cx);
    desk.drag((100.0, 100.0), (300.0, 300.0), cx);
    let width = |cx: &mut TestAppContext| desk.sheet(cx).marks[0].style.width;
    assert_eq!(width(cx), 7.0);
    let bounds = desk.view(cx).debug_bounds("Width").unwrap();
    assert_eq!(bounds.size.width, px(113.0), "as in the design");
    let mut view = desk.view(cx);
    let none = Modifiers::default();
    view.simulate_mouse_down(bounds.center(), MouseButton::Left, none);
    for x in [60.0, 80.0, 400.0] {
        let at = bounds.origin + point(px(x), px(8.0));
        view.simulate_mouse_move(at, MouseButton::Left, none);
    }
    assert_eq!(width(cx), 25.0, "it stops at its end");
    view.simulate_mouse_up(bounds.center(), MouseButton::Left, none);
    desk.hear(vec![Order::Undo(1)], cx);
    assert_eq!(width(cx), 7.0);
    desk.hear(vec![Order::Redo(1)], cx);
    assert_eq!(width(cx), 25.0);
}

#[gpui::test]
fn a_slider_that_comes_back_to_its_place_was_never_pulled(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Arrow, cx);
    desk.drag((100.0, 100.0), (300.0, 300.0), cx);
    desk.click("Color: Blue", cx);
    desk.hear(vec![Order::Undo(1)], cx);
    let bounds = desk.view(cx).debug_bounds("Width").unwrap();
    let mut view = desk.view(cx);
    let none = Modifiers::default();
    // Seven of 25 on a line that is 97 long, and half a knob before it.
    let begin = bounds.origin + point(px(8.0 + 97.0 * (7.0 - 0.5) / 24.5), px(8.0));
    view.simulate_mouse_down(begin, MouseButton::Left, none);
    for x in [60.0, 90.0] {
        let at = bounds.origin + point(px(x), px(8.0));
        view.simulate_mouse_move(at, MouseButton::Left, none);
    }
    assert_ne!(desk.sheet(cx).marks[0].style.width, 7.0);
    view.simulate_mouse_move(begin, MouseButton::Left, none);
    view.simulate_mouse_up(begin, MouseButton::Left, none);
    assert_eq!(desk.sheet(cx).marks[0].style.width, 7.0);
    assert!(
        desk.host.told.borrow().is_empty(),
        "there is nothing to tell"
    );
    // What was taken back before can still come again.
    desk.hear(vec![Order::Redo(1)], cx);
    assert_eq!(desk.sheet(cx).marks[0].style.color, Color::BLUE);
}

#[gpui::test]
fn escape_gives_up_a_slider_that_is_pulled(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Arrow, cx);
    desk.drag((100.0, 100.0), (300.0, 300.0), cx);
    let bounds = desk.view(cx).debug_bounds("Width").unwrap();
    let mut view = desk.view(cx);
    view.simulate_mouse_down(bounds.center(), MouseButton::Left, Modifiers::default());
    assert_ne!(desk.sheet(cx).marks[0].style.width, 7.0);
    desk.keys("escape", cx);
    assert_eq!(desk.sheet(cx).marks[0].style.width, 7.0);
    assert_eq!(desk.read(cx, |editor| editor.work.chosen().len()), 1);
}

#[gpui::test]
fn a_text_gets_its_looks_while_it_is_written(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Text, cx);
    desk.click_at((200.0, 100.0), cx);
    desk.write("Our", cx);
    desk.click("Color: Blue", cx);
    desk.write(" cabin", cx);
    let bounds = desk.view(cx).debug_bounds("Size").unwrap();
    desk.view(cx)
        .simulate_click(bounds.center(), Modifiers::default());
    desk.write("!", cx);
    let style = desk.sheet(cx).marks[0].style.clone();
    assert_eq!(style.words, "Our cabin!");
    assert_eq!(style.color, Color::BLUE);
    assert_ne!(style.size, Style::of(Tool::Text).size);
    desk.keys("escape", cx);
    desk.hear(vec![Order::Undo(1)], cx);
    assert!(desk.sheet(cx).marks.is_empty(), "all of it is one step");
}

#[gpui::test]
fn a_slider_works_with_the_keyboard(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Magnify, cx);
    // Six ready styles and two forms, and the first tab lands on the button in the title bar.
    let value = |desk: &Desk, cx: &mut TestAppContext| match desk.orders().pop() {
        Some(Order::Set { settings, .. }) => settings[0].clone(),
        other => panic!("{other:?} {:?}", desk.ways(cx)),
    };
    let steps = (0..80).find(|_| {
        desk.keys("tab", cx);
        desk.keys("right", cx);
        !desk.orders.borrow().is_empty()
    });
    assert!(steps.is_some(), "Tab reaches the slider");
    assert_eq!(value(&desk, cx), Setting::Bigger(Amount::To(2.1)));
    desk.keys("home", cx);
    assert_eq!(value(&desk, cx), Setting::Bigger(Amount::To(1.0)));
    desk.keys("end", cx);
    assert_eq!(value(&desk, cx), Setting::Bigger(Amount::To(5.5)));
}

#[gpui::test]
fn the_size_of_a_cropped_picture_waits_until_the_knob_is_let_go(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Crop, cx);
    let bounds = desk.view(cx).debug_bounds("Width").unwrap();
    let mut view = desk.view(cx);
    view.simulate_mouse_down(bounds.center(), MouseButton::Left, Modifiers::default());
    assert!(desk.orders().is_empty());
    view.simulate_mouse_up(bounds.center(), MouseButton::Left, Modifiers::default());
    let [Order::Crop(openctrl_core::editor::Crop::Size(width, height))] = desk.orders()[..] else {
        panic!("one crop");
    };
    assert_eq!((width, height), (391, 520));
}

#[gpui::test]
fn any_color_unfolds_below_its_row(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Text, cx);
    assert!(!desk.shows("Any: Brick", cx));
    desk.click("Edge: any color", cx);
    desk.click("Any: Brick", cx);
    let brick = Color(0x8f, 0x2a, 0x22);
    assert_eq!(desk.orders(), [set(Setting::Edge(Some(brick)))]);
    desk.click("Edge: any color", cx);
    assert!(!desk.shows("Any: Brick", cx));
}

#[gpui::test]
fn the_list_chooses_and_shift_adds(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take_for_good(Tool::Shape, cx);
    desk.drag((590.0, 390.0), (730.0, 440.0), cx);
    desk.drag((100.0, 100.0), (200.0, 160.0), cx);
    desk.orders();
    desk.click("1, Circle around Book", cx);
    assert_eq!(desk.orders(), [Order::Choose(Which::Numbers(vec![1]))]);
    let other = desk.middle("2, Circle", cx);
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    desk.view(cx).simulate_click(other, shift);
    assert_eq!(desk.orders(), [Order::Choose(Which::Numbers(vec![1, 2]))]);
    desk.view(cx).simulate_click(other, shift);
    assert_eq!(desk.orders(), [Order::Choose(Which::Numbers(vec![1]))]);
}

#[gpui::test]
fn an_effect_has_a_switch_and_its_settings(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.click("The whole picture", cx);
    desk.click("Shadow", cx);
    assert_eq!(desk.orders(), [Order::Effect(Effect::Shadow, Vec::new())]);
    assert_eq!(desk.sheet(cx).whole.shadow.unwrap().soft, 18.0);
    assert!(desk.shows("preview", cx), "it unfolds");
    assert!(desk.shows("Soft", cx));
    desk.click("Shadow settings", cx);
    assert!(!desk.shows("preview", cx));
    desk.click("Shadow", cx);
    assert_eq!(desk.orders(), [Order::TakeOff(Effect::Shadow)]);
}

#[gpui::test]
fn an_effect_that_is_off_begins_as_its_settings_show_it(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.click("The whole picture", cx);
    desk.click("Edges settings", cx);
    desk.click("Form: Waves", cx);
    let edges = desk.sheet(cx).whole.edges.unwrap();
    assert_eq!((edges.form, edges.sides), (EdgeForm::Waves, Sides::Bottom));
    desk.hear(vec![Order::Undo(1)], cx);
    assert!(desk.sheet(cx).whole.edges.is_none());
    desk.click("Light and color settings", cx);
    let bounds = desk.view(cx).debug_bounds("Contrast").unwrap();
    let mut view = desk.view(cx);
    let none = Modifiers::default();
    view.simulate_mouse_down(bounds.center(), MouseButton::Left, none);
    for x in [70.0, 90.0] {
        let at = bounds.origin + point(px(x), px(8.0));
        view.simulate_mouse_move(at, MouseButton::Left, none);
        let light = desk.sheet(cx).whole.light.unwrap();
        assert!(light.contrast > 0.2 && light.brightness == 0.08);
    }
    view.simulate_mouse_up(bounds.center(), MouseButton::Left, none);
    desk.hear(vec![Order::Undo(1)], cx);
    assert!(desk.sheet(cx).whole.light.is_none(), "one pull, one step");
}

#[gpui::test]
fn a_color_is_replaced_by_the_one_that_has_the_ring(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.click("The whole picture", cx);
    desk.click("Replace a color settings", cx);
    desk.click("Old color: Red", cx);
    let replaced = desk.sheet(cx).whole.replaced.unwrap();
    assert_eq!((replaced.from, replaced.to), (Color::RED, Color::BLUE));
}

#[gpui::test]
fn a_caption_gets_own_words(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.click("The whole picture", cx);
    desk.click("Caption", cx);
    desk.click("Own words", cx);
    desk.click("caption", cx);
    desk.write("Our cabin in June", cx);
    let words = |cx: &mut TestAppContext| desk.sheet(cx).whole.caption.unwrap().words;
    assert_eq!(words(cx), "Our cabin in June");
    desk.keys("enter", cx);
    assert_eq!(words(cx), "Our cabin in June", "Return keeps them");
    desk.hear(vec![Order::Undo(1)], cx);
    assert_eq!(words(cx), "", "all letters are one step");
    desk.click("Own words", cx);
    assert!(!desk.shows("caption", cx));
}

#[gpui::test]
fn all_words_can_become_bars_and_come_back(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Simplify, cx);
    desk.click("The whole picture at once", cx);
    assert_eq!(desk.sheet(cx).marks.len(), 1);
    desk.click("The whole picture at once", cx);
    assert!(desk.sheet(cx).marks.is_empty());
}

#[gpui::test]
fn a_look_can_be_kept_used_renamed_and_forgotten(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Arrow, cx);
    desk.click("Keep as my style", cx);
    let names = |desk: &Desk| -> Vec<String> {
        let styles = desk.host.styles.borrow();
        styles.iter().map(|style| style.name.clone()).collect()
    };
    assert_eq!(names(&desk), ["Red arrow"]);
    desk.click("Color: Blue", cx);
    desk.hear(vec![Order::KeepStyle("Way".into())], cx);
    assert_eq!(names(&desk), ["Red arrow", "Way"]);
    desk.take(Tool::Move, cx);
    desk.click("My styles", cx);
    desk.orders();
    desk.click("Red arrow", cx);
    assert!(matches!(
        &desk.orders()[..],
        [Order::Style(OwnStyle::Use(name))] if name == "Red arrow"
    ));
    let next = |editor: &PhotoWindow| (editor.work.tool(), editor.work.style().color);
    assert_eq!(desk.read(cx, next), (Tool::Arrow, Color::RED));
    assert_eq!(desk.read(cx, PhotoWindow::shown_tool), Tool::MyStyles);
    desk.hear(
        vec![Order::Style(OwnStyle::Rename("way".into(), "Path".into()))],
        cx,
    );
    assert_eq!(names(&desk), ["Red arrow", "Path"]);
    desk.click("Forget this style", cx);
    assert_eq!(names(&desk), ["Red arrow"]);
    let done = desk.hear(vec![Order::Style(OwnStyle::Use("Gone".into()))], cx);
    let [Done::Not(why)] = &done[..] else {
        panic!("{done:?}");
    };
    assert_eq!(why, "There is no style Gone. You have Red arrow.");
}

#[gpui::test]
fn a_kept_look_is_called_after_the_color_that_one_sees_first(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    for tool in [Tool::Bubble, Tool::Shape, Tool::Steps, Tool::Magnify] {
        desk.take(tool, cx);
        desk.click("Keep as my style", cx);
    }
    let styles = desk.host.styles.borrow();
    let names: Vec<&str> = styles.iter().map(|style| &style.name[..]).collect();
    assert_eq!(
        names,
        ["Red bubble", "Red shape", "Red steps", "Red magnify"]
    );
}

#[gpui::test]
fn a_style_that_could_not_be_kept_is_not_shown(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    *desk.host.keeps.borrow_mut() = Err("It could not be saved.".into());
    desk.take(Tool::Arrow, cx);
    desk.click("Keep as my style", cx);
    assert_eq!(*desk.host.told.borrow(), ["It could not be saved."]);
    desk.click("My styles", cx);
    assert!(!desk.shows("Red arrow", cx));
}

#[gpui::test]
fn a_style_from_before_is_there(cx: &mut TestAppContext) {
    let host = FakeHost::default();
    host.styles.borrow_mut().push(KeptStyle {
        name: "Loud".into(),
        set: "Work colors".into(),
        tool: Tool::Bubble,
        style: Style::of(Tool::Bubble),
    });
    let desk = Desk::with(sheet(780, 520), host, cx);
    desk.click("My styles", cx);
    assert!(desk.shows("Loud", cx));
    let set = desk
        .window
        .read_with(cx, |editor, cx| editor.fields.sets.read(cx).chosen_name());
    assert_eq!(set.unwrap(), Some("Work colors".into()));
}

fn last(number: u64, name: &str, length: Option<&str>) -> LastPicture {
    let mut small = Pixmap::new(104, 58).unwrap();
    small.data_mut().fill(255);
    LastPicture {
        number,
        name: name.into(),
        when: "Yesterday".into(),
        length: length.map(String::from),
        small: Arc::new(small),
        open: number == 1,
    }
}

#[gpui::test]
fn the_last_pictures_can_be_opened(cx: &mut TestAppContext) {
    let host = FakeHost::default();
    *host.last.borrow_mut() = vec![
        last(1, "Heron cabin", None),
        last(7, "How to book", Some("0:48")),
    ];
    let desk = Desk::with(sheet(780, 520), host, cx);
    desk.click("How to book, Yesterday, 0:48 long", cx);
    assert_eq!(*desk.host.opened.borrow(), [7]);
    desk.host.last.borrow_mut().pop();
    desk.window
        .update(cx, |editor, _, cx| editor.look_again(cx))
        .unwrap();
    cx.run_until_parked();
    assert!(!desk.shows("How to book, Yesterday, 0:48 long", cx));
    desk.click("Library", cx);
    desk.click("Take", cx);
    assert_eq!((desk.host.library.get(), desk.host.taken.get()), (1, 1));
}

#[gpui::test]
fn own_pictures_become_symbols(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Symbol, cx);
    desk.click("Heart", cx);
    let [Order::Set { settings, .. }] = &desk.orders()[..] else {
        panic!("one order");
    };
    assert_eq!(
        settings[0],
        Setting::Symbol(openctrl_core::editor::Symbol::Heart)
    );
    desk.click("Add your own", cx);
    desk.window
        .update(cx, |editor, _, cx| {
            editor.ways.collection = 2;
            editor.look_again(cx);
        })
        .unwrap();
    cx.run_until_parked();
    desk.click("Our sign", cx);
    let [Order::Set { settings, .. }] = &desk.orders()[..] else {
        panic!("one order");
    };
    let own = openctrl_core::editor::Symbol::Own("Our sign".into());
    assert_eq!(settings[..], [Setting::Symbol(own)]);
}

#[gpui::test]
fn the_look_follows_the_settings_of_openctrl(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    assert!(!desk.read(cx, PhotoWindow::is_dark));
    let preferences = desk.read(cx, |editor| editor.preferences.clone());
    preferences.update(cx, |preferences, cx| {
        preferences.change(|settings| settings.appearance = Appearance::Dark, cx);
    });
    cx.run_until_parked();
    assert!(desk.read(cx, PhotoWindow::is_dark));
}

#[gpui::test]
fn tab_reaches_every_button_and_comes_back(cx: &mut TestAppContext) {
    let host = FakeHost::default();
    *host.last.borrow_mut() = vec![last(1, "Heron cabin", None), last(7, "How to book", None)];
    let desk = Desk::with(sheet(780, 520), host, cx);
    desk.take(Tool::Fill, cx);
    let mut reached = Vec::new();
    loop {
        desk.keys("tab", cx);
        let mut view = desk.view(cx);
        let now = view.update(|window, cx| window.focused(cx).unwrap());
        if reached.first() == Some(&now) {
            break;
        }
        assert!(!reached.contains(&now), "stuck after {}", reached.len());
        reached.push(now);
    }
    let (desk_itself, title, tools, chips, last) = (1, 7, 20, 3 + 3, 2);
    let settings_of_fill = 6 + 3;
    let all = desk_itself + title + tools + chips + settings_of_fill + last;
    assert_eq!(reached.len(), all);
}

#[gpui::test]
fn several_steps_keep_their_own_numbers(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take_for_good(Tool::Steps, cx);
    assert!(desk.shows("Next one", cx));
    desk.click_at((100.0, 100.0), cx);
    desk.click_at((300.0, 100.0), cx);
    desk.hear(vec![Order::Choose(Which::All)], cx);
    assert!(desk.shows("Size", cx) && !desk.shows("Next one", cx));
}
