//! Code and long texts go into a field in one piece, over the clipboard, and the person gets back what they had copied.

use super::act::Done;
use super::*;

const CODE: &str = "def total(rows):\n    if not rows:\n        return 0\n\treturn sum(rows)\n";
const COPIED: &str = "what the person had copied";

/// Closes every bracket, as editors do.
fn an_editor(value: &str) -> (Desk, Vec<Element>) {
    let (desk, all) = Desk::new(&format!("AXTextArea Script={value}\nAXTextField Name="));
    desk.app.makes(|it| it.replace('(', "()"));
    fake::has_copied(COPIED);
    (desk, all)
}

fn type_into(desk: &mut Desk, name: &str, text: &str) -> Done {
    let look = desk.look();
    desk.run(&look, Action::Type(id(&look, name), text.into()))
}

#[test]
fn code_arrives_as_it_was_written_and_the_clipboard_is_given_back() {
    let (mut desk, all) = an_editor("");
    assert_eq!(type_into(&mut desk, "Script", CODE), Ok(None));
    assert_eq!(content(&all[0]), CODE);
    assert_eq!(fake::copied(), COPIED);
    // In one piece, so nobody sees half of it.
    assert_eq!(desk.sent().len(), 1, "{:?}", desk.sent());
}

#[test]
fn code_that_replaces_all_of_a_field_goes_the_same_way() {
    let (mut desk, all) = an_editor("old()");
    // It cannot be set as a whole.
    fake::set(&all[0], "AXSelectedTextRange", Value::Range(0, 5));
    fake::takes_quietly(&all[0]);
    let look = desk.look();
    let write = Action::SetValue(id(&look, "Script"), CODE.into());
    assert_eq!(desk.run(&look, write), Ok(None));
    assert_eq!(content(&all[0]), CODE);
    assert_eq!(fake::copied(), COPIED);
}

/// About as much as an AI writes in one step, with quotation marks and letters of other scripts.
fn part(number: usize) -> String {
    let line = "\u{201c}Come back,\u{201d} it said. \u{935}\u{939} \u{932}\u{94c}\u{91f} \u{906}\u{92f}\u{93e}\u{964} \
                \u{b85}\u{bb5}\u{ba9}\u{bcd} \u{bb5}\u{ba8}\u{bcd}\u{ba4}\u{bbe}\u{ba9}\u{bcd}. The sea is not angry any more \u{1f600}";
    let lines: Vec<_> = (0..20).map(|it| format!("{number}.{it} {line}")).collect();
    lines.join("\n\n")
}

fn a_document(value: &str) -> (Desk, Vec<Element>) {
    let (desk, all) = Desk::new(&format!("AXTextArea Page={value}\nAXTextField Search="));
    fake::has_copied(COPIED);
    (desk, all)
}

/// Letter by letter it takes long, and every line break is a Return that can press something.
#[test]
fn a_long_story_arrives_part_by_part_behind_what_was_there() {
    let (mut desk, all) = a_document("What they wrote themselves.");
    let mut wanted = String::from("What they wrote themselves.");
    for number in 1..=3 {
        assert_eq!(type_into(&mut desk, "Page", &part(number)), Ok(None));
        wanted += &part(number);
        assert!(content(&all[0]) == wanted, "{number}");
        assert_eq!(fake::copied(), COPIED);
        if number == 2 {
            // Something else had the keyboard meanwhile, and the field selects its text when it gets it back.
            let whole = Value::Range(0, wanted.encode_utf16().count());
            fake::set(&all[0], "AXSelectedTextRange", whole);
            desk.app.focus(&all[1]);
        }
    }
    let sent = desk.sent();
    let keys: Vec<_> = sent.iter().filter(|it| !it.starts_with("set ")).collect();
    assert_eq!(keys, ["pasted"; 3]);
}

/// There, the one behind a message sends it.
#[test]
fn the_line_breaks_behind_a_long_text_are_keys() {
    let (mut desk, all) = a_document("");
    let text = part(1) + "\n\n";
    assert_eq!(type_into(&mut desk, "Page", &text), Ok(None));
    assert!(content(&all[0]) == part(1));
    assert_eq!(desk.sent(), ["pasted", "return", "return"]);
}

/// Otherwise the next part would stand behind half of this one.
#[test]
fn a_long_text_that_arrives_only_in_part_is_not_called_done() {
    // With such quotation marks it looks like code.
    let plain = part(1).replace(['\u{201c}', '\u{201d}'], "\"") + "\n\nThe end of it.";
    for text in [part(1), plain] {
        let (mut desk, all) = a_document("");
        let (page, half) = (all[0].clone(), text.chars().take(600).collect::<String>());
        fake::when_pasted(move || fake::set(&page, "AXValue", fake::text(&half)));
        let done = type_into(&mut desk, "Page", &text);
        assert_eq!(done, Err(Trouble::Unclear), "{text}");
        assert_eq!(desk.sent(), ["pasted"]);
        fake::time_goes_by();
        assert_eq!(fake::copied(), COPIED);
    }
}

/// For an editor that does not tell what was pasted into it.
fn shows_something_else(page: &Element) {
    fake::set(page, "AXValue", fake::text("another line"));
    fake::set(page, "AXSelectedTextRange", Value::Range(0, 0));
}

/// Many editors on a web page never say what is in them, so this is so after every part. The second loan must not take the first part
/// for something that the person had copied, or their next paste would put it into a chat.
#[test]
fn two_parts_that_nobody_saw_arrive_cost_the_person_nothing() {
    let (mut desk, all) = a_document("");
    for number in 1..=3 {
        let page = all[0].clone();
        fake::when_pasted(move || shows_something_else(&page));
        let done = type_into(&mut desk, "Page", &part(number));
        assert_eq!(done, Err(Trouble::Unclear));
        assert!(fake::copied() == part(number), "an app may still fetch it");
    }
    assert_eq!(desk.sent(), ["pasted"; 3]);
    fake::time_goes_by();
    assert_eq!(fake::copied(), COPIED);
}

/// Some editors never say that it has arrived, and nobody waits for that after "stop".
#[test]
fn stop_ends_the_look_whether_a_text_has_arrived() {
    let (mut desk, all) = a_document("");
    let look = desk.look();
    let write = Action::Type(id(&look, "Page"), part(1));
    let target = desk.mac.find(&write, &look).unwrap();
    let signal = Signal::default();
    let (page, person) = (all[0].clone(), signal.clone());
    fake::when_pasted(move || {
        shows_something_else(&page);
        person.stop();
    });
    let began = Instant::now();
    let done = desk.mac.act(approve(&write, &target), &signal);
    assert_eq!(done, Err(Trouble::Unclear));
    assert!(began.elapsed() < super::act::PASTES);
}

/// Whoever says "paste" means what they have copied themselves.
#[test]
fn a_text_that_still_lies_there_is_not_what_the_person_pastes() {
    let (mut desk, all) = a_document("");
    let page = all[0].clone();
    fake::when_pasted(move || shows_something_else(&page));
    let done = type_into(&mut desk, "Page", &part(1));
    assert_eq!(done, Err(Trouble::Unclear));
    let paste = Keys {
        key: "v".into(),
        main: true,
        ..Keys::default()
    };
    crate::keep::before_keys(&paste);
    assert_eq!(fake::copied(), COPIED);
}

/// Such an editor tells only the lines around the caret, and they are all of the field for whoever asks.
#[test]
fn code_is_there_if_an_editor_shows_the_lines_at_its_end() {
    let (mut desk, all) = an_editor("import rows");
    let script = all[0].clone();
    let last = CODE.trim_start_matches("def total(rows):\n");
    fake::when_pasted(move || fake::set(&script, "AXValue", fake::text(last)));
    assert_eq!(type_into(&mut desk, "Script", CODE), Ok(None));
}

/// Everything else is typed as before, and nobody touches the clipboard for it.
#[test]
fn only_code_and_long_texts_in_a_field_with_several_lines_are_pasted() {
    let long = part(1);
    for (name, text) in [
        ("Script", "Dear Kim,\nsee you on Sunday.\n"),
        ("Script", "total(rows)"),
        ("Name", "total(rows)"),
        ("Name", CODE),
        ("Name", &long),
    ] {
        let (mut desk, _) = an_editor("");
        assert_eq!(type_into(&mut desk, name, text), Ok(None), "{text}");
        assert!(desk.sent().iter().any(|it| it.starts_with("typed")));
        assert_eq!(fake::times_copied(), 1, "{text}");
    }
}

/// Then a question of the system would come up, or a password would stay there for good.
#[test]
fn a_clipboard_that_cannot_be_given_back_is_left_alone() {
    let (mut desk, _) = an_editor("");
    fake::keeps_its_clipboard();
    assert_eq!(type_into(&mut desk, "Script", CODE), Ok(None));
    assert!(desk.sent().iter().any(|it| it.starts_with("typed")));
    assert_eq!((fake::copied(), fake::times_copied()), (COPIED.into(), 1));
}

/// Otherwise it would paste what the person had copied, which can be anything.
#[test]
fn an_app_that_is_busy_never_gets_what_the_person_had_copied() {
    let (mut desk, all) = an_editor("");
    let look = desk.look();
    let write = Action::Type(id(&look, "Script"), CODE.into());
    let target = desk.mac.find(&write, &look).unwrap();
    desk.app.is_behind(usize::MAX);
    let done = desk.mac.act(approve(&write, &target), &Signal::default());
    assert_eq!(done, Err(Trouble::Unclear));
    desk.app.catch_up();
    assert_eq!(content(&all[0]), CODE);
    fake::time_goes_by();
    assert_eq!(fake::copied(), COPIED);
}

#[test]
fn what_somebody_copies_meanwhile_stays() {
    let (mut desk, all) = an_editor("");
    fake::when_pasted(|| fake::has_copied("something new"));
    assert_eq!(type_into(&mut desk, "Script", CODE), Ok(None));
    assert_eq!(content(&all[0]), CODE);
    assert_eq!(fake::copied(), "something new");
}

#[test]
fn an_empty_clipboard_is_empty_again() {
    let (mut desk, all) = an_editor("");
    fake::has_copied("");
    assert_eq!(type_into(&mut desk, "Script", CODE), Ok(None));
    assert_eq!(
        (content(&all[0]), fake::copied()),
        (CODE.into(), String::new())
    );
}

#[test]
fn nothing_is_pasted_after_stop_or_into_another_field() {
    let (mut desk, all) = an_editor("");
    let look = desk.look();
    let write = Action::Type(id(&look, "Script"), CODE.into());
    let target = desk.mac.find(&write, &look).unwrap();
    let signal = Signal::default();
    let person = signal.clone();
    fake::when_lent(move || person.stop());
    let done = desk.mac.act(approve(&write, &target), &signal);
    assert_eq!(done, Err(Trouble::Stopped));
    assert_eq!(
        (content(&all[0]), fake::copied()),
        (String::new(), COPIED.into())
    );

    let (app, name) = (desk.app.app.clone(), all[1].clone());
    fake::when_lent(move || fake::set(&app, "AXFocusedUIElement", Value::One(name)));
    let done = type_into(&mut desk, "Script", CODE);
    assert!(matches!(done, Err(Trouble::LostFocus(_))), "{done:?}");
    assert_eq!(
        (content(&all[1]), fake::copied()),
        (String::new(), COPIED.into())
    );
}
