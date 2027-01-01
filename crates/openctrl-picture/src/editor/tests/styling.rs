//! How marks look, and the styles of the person.

use super::*;
use openctrl_core::editor::{Amount, BubbleForm, OwnStyle, Tip};

fn color(color: Color) -> Setting {
    Setting::Color(color)
}

#[test]
fn a_setting_goes_to_the_chosen_mark_and_not_to_the_tool() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    does(&mut editor, set(Which::Chosen, color(Color::BLUE)));
    assert_eq!(editor.style().color, Color::BLUE);
    assert_eq!(editor.style_of(Tool::Arrow).color, Color::RED);
}

#[test]
fn each_tool_remembers_its_own_style() {
    let mut editor = page(1.0);
    does(&mut editor, Order::Take(Tool::Arrow));
    does(&mut editor, set(Which::Chosen, color(Color::BLUE)));
    does(&mut editor, Order::Take(Tool::Shape));
    does(&mut editor, set(Which::Chosen, color(Color::GREEN)));
    does(&mut editor, Order::Take(Tool::Arrow));
    assert_eq!(editor.style().color, Color::BLUE);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    does(&mut editor, put(Tool::Shape, named("Save")));
    assert_eq!(mark(&editor, 1).style.color, Color::BLUE);
    assert_eq!(mark(&editor, 2).style.edge, Some(Color::GREEN));
    // What was said with one arrow is only about that one.
    let red = put_with(Tool::Arrow, named("Cancel"), vec![color(Color::AMBER)]);
    does(&mut editor, red);
    assert_eq!(editor.style_of(Tool::Arrow).color, Color::BLUE);
}

#[test]
fn a_setting_that_a_tool_does_not_have_is_said() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    refuses(&mut editor, set(Which::Chosen, Setting::Bold(true)));
    refuses(&mut editor, set(Which::Chosen, color(Color::RED)));
    does(&mut editor, set(Which::Chosen, Setting::Start(Tip::Dot)));
    does(&mut editor, put(Tool::Text, At::Free));
    does(&mut editor, set(Which::All, Setting::Bold(true)));
    assert!(mark(&editor, 2).style.bold);
}

#[test]
fn bigger_letters_stay_in_the_picture() {
    for tool in [Tool::Text, Tool::Bubble, Tool::Symbol, Tool::Steps] {
        let mut editor = page(1.5);
        does(
            &mut editor,
            put_with(tool, At::Spot(Spot::BottomRight), words("Here")),
        );
        let old = bounds(&editor, 1);
        does(
            &mut editor,
            set(Which::Chosen, Setting::Size(Amount::Steps(3.0))),
        );
        assert!(bounds(&editor, 1).height > old.height, "{tool:?}");
        all_inside(&editor);
        does(
            &mut editor,
            set(Which::Chosen, Setting::Size(Amount::To(1e9))),
        );
        all_inside(&editor);
    }
}

#[test]
fn a_bubble_that_does_not_grow_keeps_its_size() {
    let mut editor = page(1.0);
    does(
        &mut editor,
        put_with(Tool::Bubble, named("Save"), words("Hi")),
    );
    does(
        &mut editor,
        set(Which::Chosen, Setting::GrowsWithWords(false)),
    );
    let old = bounds(&editor, 1);
    does(
        &mut editor,
        set(Which::Chosen, Setting::Size(Amount::Steps(4.0))),
    );
    same_area(&bounds(&editor, 1), &old);
    does(
        &mut editor,
        set(Which::Chosen, Setting::GrowsWithWords(true)),
    );
    does(
        &mut editor,
        set(Which::Chosen, Setting::Bubble(BubbleForm::Cloud)),
    );
    assert!(bounds(&editor, 1).height > old.height);
}

#[test]
fn several_steps_get_numbers_in_a_row() {
    let mut editor = page(1.0);
    let all = At::Each(vec![named("Save"), named("Cancel"), named("Price 20")]);
    does(&mut editor, put(Tool::Steps, all));
    does(&mut editor, set(Which::All, Setting::Number(5)));
    let numbers: Vec<u32> = editor
        .sheet()
        .marks
        .iter()
        .map(|it| it.style.number)
        .collect();
    assert_eq!(numbers, [5, 6, 7]);
}

#[test]
fn my_red_style() {
    let mut editor = page(1.0);
    does(
        &mut editor,
        put_with(
            Tool::Arrow,
            named("Save"),
            vec![color(Color::BLUE), Setting::Width(Amount::To(9.0))],
        ),
    );
    does(&mut editor, Order::KeepStyle("Blue and wide".into()));
    assert_eq!(editor.own_styles().len(), 1);
    let use_it = |name: &str| Order::Style(OwnStyle::Use(name.into()));
    does(&mut editor, put(Tool::Line, named("Price 20")));
    does(&mut editor, use_it("my blue and wide style"));
    assert_eq!(mark(&editor, 2).style.width, 9.0);
    assert_eq!(mark(&editor, 2).style.color, Color::BLUE);
    does(&mut editor, put_with(Tool::Text, At::Free, words("Hi")));
    does(&mut editor, use_it("blue"));
    let text = &mark(&editor, 3).style;
    assert_eq!((text.color, text.words.as_str()), (Color::BLUE, "Hi"));
    // With nothing chosen it goes to the tool.
    does(&mut editor, Order::LetGo);
    does(&mut editor, use_it("blue"));
    assert_eq!(editor.tool(), Tool::Arrow);
    assert_eq!(editor.style().width, 9.0);
}

#[test]
fn styles_are_renamed_deleted_and_never_mixed_up() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    does(&mut editor, Order::KeepStyle("One".into()));
    does(&mut editor, Order::KeepStyle("Two".into()));
    assert!(does(&mut editor, Order::KeepStyle(" one ".into())).contains("instead"));
    assert_eq!(editor.own_styles().len(), 2);
    let style = |it: OwnStyle| Order::Style(it);
    refuses(
        &mut editor,
        style(OwnStyle::Rename("One".into(), "two".into())),
    );
    refuses(&mut editor, style(OwnStyle::Use("three".into())));
    refuses(&mut editor, style(OwnStyle::Forget(String::new())));
    for name in ["", " … ", &"long ".repeat(50)] {
        refuses(&mut editor, Order::KeepStyle(name.into()));
    }
    does(
        &mut editor,
        style(OwnStyle::Rename("One".into(), "Three".into())),
    );
    does(&mut editor, style(OwnStyle::Forget("two".into())));
    assert_eq!(editor.own_styles()[0].name, "Three");
}

/// A style is for other marks, and what stood in this one may be meant for nobody else.
#[test]
fn a_kept_style_has_no_words_and_no_number() {
    let mut editor = page(1.0);
    let mut settings = words("Our cabin");
    settings.push(Setting::SeeThrough(Amount::To(35.0)));
    does(&mut editor, put_with(Tool::Bubble, At::Free, settings));
    does(&mut editor, Order::KeepStyle("Bubble".into()));
    for _ in 0..3 {
        does(&mut editor, put(Tool::Steps, named("Save")));
    }
    assert_eq!(mark(&editor, 4).style.number, 3);
    does(&mut editor, Order::KeepStyle("Steps".into()));
    let [bubble, steps] = editor.own_styles() else {
        panic!("two styles");
    };
    assert_eq!(bubble.style.words, "");
    assert!((bubble.style.see_through - 0.35).abs() < 0.001);
    assert_eq!(steps.style.number, 1);
    let text = crate::write_styles(editor.own_styles());
    assert!(!text.contains("cabin"), "{text}");
}

#[test]
fn styles_come_back_from_their_text() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Steps, named("Save")));
    does(&mut editor, Order::KeepStyle("Mine".into()));
    let text = crate::write_styles(editor.own_styles());
    let mut other = page(2.0);
    other.know_own_styles(crate::read_styles(&text).unwrap());
    assert_eq!(other.own_styles(), editor.own_styles());
    assert_eq!(other.own_style("my mine style").unwrap().tool, Tool::Steps);
    assert!(other.own_style("yours").is_none());
}

#[test]
fn styles_lie_in_sets() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    does(&mut editor, Order::KeepStyle("One".into()));
    editor.keep_styles_in(" Work  colors ");
    does(&mut editor, Order::KeepStyle("Two".into()));
    let sets = |editor: &Editor| -> Vec<String> {
        let all = editor.own_styles().iter();
        all.map(|own| own.set.clone()).collect()
    };
    assert_eq!(sets(&editor), [crate::FIRST_SET, "Work colors"]);
    assert!(matches!(
        editor.rename_set("Work colors", "..."),
        Done::Not(_)
    ));
    assert!(matches!(
        editor.rename_set("Work colors", "Office"),
        Done::Changed(_)
    ));
    does(&mut editor, Order::KeepStyle("Three".into()));
    assert_eq!(sets(&editor), [crate::FIRST_SET, "Office", "Office"]);
}

#[test]
fn a_style_of_the_person_goes_to_the_marks_that_are_chosen() {
    let mut editor = page(1.0);
    let red_and_wide = vec![color(Color::BLUE), Setting::Width(Amount::To(9.0))];
    does(
        &mut editor,
        put_with(Tool::Arrow, named("Save"), red_and_wide),
    );
    does(&mut editor, Order::KeepStyle("Wide".into()));
    does(&mut editor, put(Tool::Arrow, named("Cancel")));
    // Whoever looks for it among their styles still has the mark.
    does(&mut editor, Order::Take(Tool::MyStyles));
    does(&mut editor, Order::Style(OwnStyle::Use("Wide".into())));
    assert_eq!(mark(&editor, 2).style.width, 9.0);
    // Without one it is for the next arrow, whatever was in the hand before.
    does(&mut editor, Order::Take(Tool::Bubble));
    does(&mut editor, Order::Take(Tool::MyStyles));
    does(&mut editor, Order::Style(OwnStyle::Use("Wide".into())));
    assert_eq!((editor.tool(), editor.style().width), (Tool::Arrow, 9.0));
}

/// The change itself can be seen, and this cannot.
#[test]
fn what_one_should_know_about_a_change_stands_alone() {
    let mut editor = page(1.0);
    let black = editor.carry_out(&put(Tool::Hide, named("Save")));
    assert_eq!(black.warning(), None);
    let blur = || {
        let cover = vec![Setting::Cover(openctrl_core::editor::Cover::Blur)];
        put_with(Tool::Hide, named("Cancel"), cover)
    };
    let warning = "Blurred words can sometimes be read again. Black out is safe.";
    assert_eq!(editor.carry_out(&blur()).warning(), Some(warning));
    assert_eq!(editor.carry_out(&blur()).warning(), None, "only once");
    assert_eq!(Done::Not("It is too small.".into()).warning(), None);
}

/// Until the fonts are loaded, the picture is on the screen already, and the first mark may be, too.
#[test]
fn the_letters_can_come_later() {
    let things = page(1.0).sheet().clone();
    let mut editor = Editor::new(things, Letters::none());
    does(
        &mut editor,
        put_with(Tool::Text, At::Spot(Spot::Top), words("Here it is")),
    );
    let size = |editor: &Editor| editor.ruler().bounds(mark(editor, 1));
    let guessed = size(&editor);
    editor.use_letters(letters());
    assert_ne!(size(&editor), guessed);
    does(&mut editor, Order::Undo(1));
    assert!(editor.sheet().marks.is_empty(), "nothing else is lost");
}
