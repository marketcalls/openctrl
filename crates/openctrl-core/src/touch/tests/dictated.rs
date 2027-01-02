//! Signs and new lines that are said in the middle of a text.

use super::*;
use crate::Wish;

/// Said aloud. Whoever types into the bar has the signs on the keyboard.
fn hears(text: &str, desk: &mut Desk) -> Touched {
    let touch = read(text).unwrap_or_else(|| panic!("{text}"));
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    let told = Told {
        words: Some(text.into()),
        spoken: true,
        ..Told::default()
    };
    carry_out_as_told(&touch, desk, Some(System::Mac), &go, &told)
}

fn value(desk: &Desk) -> &str {
    desk.controls[0].value.as_deref().unwrap()
}

fn typed(text: &str) -> Action {
    Action::Type(ControlId(1), text.into())
}

fn new_line() -> Action {
    let keys = Keys {
        key: "return".into(),
        shift: true,
        ..Keys::default()
    };
    Action::Key(ControlId(1), keys)
}

#[test]
fn a_letter_can_be_dictated_in_one_breath() {
    let mut desk = writing("");
    let said = "Type Dear Sam comma new paragraph thank you for your letter full stop.";
    assert_eq!(hears(said, &mut desk), done("Typed it"));
    assert_eq!(value(&desk), "Dear Sam,\n\nthank you for your letter.");
    // In a chat, a line break within the text would send the first part.
    let steps = [
        typed("Dear Sam,"),
        new_line(),
        new_line(),
        typed("thank you for your letter."),
    ];
    assert_eq!(desk.did, steps);
    // What comes next is behind it, and all of it is one text.
    hears("Type See you soon", &mut desk);
    assert!(value(&desk).ends_with("your letter. See you soon"));
    hears("scratch that", &mut desk);
    hears("scratch that", &mut desk);
    assert_eq!(value(&desk), "");
}

/// "Not today, but tomorrow" can be the next sentence, and "not Sam" is one only if Sam is in the text.
#[test]
fn what_is_not_meant_has_to_stand_in_the_text() {
    let mut desk = writing("");
    says("type Hi Sam", &mut desk);
    says("type I am late", &mut desk);
    let typed = desk.last.as_ref().unwrap();
    let corrects = |words: &str| typed.is_corrected_by(&Wish::spoken(words, None));
    for words in ["Not Sam, Kim.", "No, not Sam, Kim", "not late, early"] {
        assert_eq!(corrects(words), !words.starts_with("No,"), "{words}");
    }
    for words in [
        "Not today, but tomorrow.",
        "Not Sam,",
        "Not, Kim",
        "Sam, not Kim",
    ] {
        assert!(!corrects(words), "{words}");
    }
}

#[test]
fn a_new_line_outside_of_a_text_leads_into_one() {
    let mut desk = writing("");
    desk.controls[0].focused = false;
    let Touched::Over(Outcome::Said(why)) = says("new line", &mut desk) else {
        panic!("it was pressed");
    };
    assert!(
        why.contains("Say “click” and the name of the field"),
        "{why}"
    );
}

#[test]
fn a_text_can_end_with_a_new_line() {
    let mut desk = writing("");
    hears("Type Milk new line", &mut desk);
    hears("Type Eggs", &mut desk);
    assert_eq!(value(&desk), "Milk\nEggs");
    // Its dot is not lost, but no second sign gets one.
    let mut desk = writing("");
    hears("Type Dear Sam and Kim comma.", &mut desk);
    hears("Type Thank you", &mut desk);
    assert_eq!(value(&desk), "Dear Sam and Kim, Thank you");
}

#[test]
fn a_list_in_a_document_gets_a_new_point_for_each_line() {
    let mut desk = writing("");
    desk.app = "com.apple.iwork.pages";
    hears("Type Milk new line Eggs", &mut desk);
    let Action::Key(_, keys) = &desk.did[1] else {
        panic!("{:?}", desk.did)
    };
    assert_eq!((keys.key.as_str(), keys.shift), ("return", false));
}

#[test]
fn a_new_line_goes_only_where_there_are_lines() {
    for role in [Role::TextField, Role::Cell] {
        let mut desk = writing("");
        desk.controls[0].role = role;
        desk.controls[0].name = "B7".into();
        let said = hears("type Milk new line Eggs", &mut desk);
        let only_one = "This field has only one line.";
        assert_eq!(said, Touched::Over(Outcome::Said(only_one.into())));
        assert!(desk.did.is_empty(), "nothing of it is written");
        assert_eq!(hears("type Milk comma Eggs", &mut desk), done("Typed it"));
        assert_eq!(desk.did, [typed("Milk, Eggs")], "{role:?}");
    }
}

#[test]
fn a_field_that_is_named_gets_all_of_it() {
    let mut desk = writing("");
    desk.controls[0].focused = false;
    desk.controls[1].focused = true;
    hears("type Milk new line Eggs in the note", &mut desk);
    assert_eq!(value(&desk), "Milk\nEggs");
    assert_eq!(desk.controls[1].value, None);
    // Also if it begins with the key.
    let mut desk = writing("Milk");
    desk.controls[0].focused = false;
    desk.controls[1].focused = true;
    hears("type new line Eggs in the note", &mut desk);
    assert_eq!(desk.did.first(), Some(&new_line()));
}

/// Something else can come to the front between two lines.
#[test]
fn nothing_more_is_typed_once_the_field_is_gone() {
    let go_on = |change: fn(&mut Desk)| {
        let mut desk = writing("");
        desk.after_the_first = Some(change);
        (hears("type Milk new line Eggs", &mut desk), desk)
    };
    for change in [
        |desk: &mut Desk| desk.window = 9,
        |desk: &mut Desk| desk.app = "com.example.other",
        |desk: &mut Desk| {
            desk.controls[0].focused = false;
            desk.controls[1].focused = true;
        },
    ] {
        let (end, desk) = go_on(change);
        assert_eq!(end, Touched::Over(Outcome::Stuck(Trouble::Gone)));
        assert_eq!(desk.did, [typed("Milk")]);
    }
    // Some fields are called "Write a message" only as long as they are empty.
    let (end, desk) = go_on(|desk| desk.controls[0].name.clear());
    assert_eq!(end, done("Typed it"));
    assert_eq!(value(&desk), "Milk\nEggs");
}

#[test]
fn who_types_the_command_gets_the_words() {
    let mut desk = writing("");
    says("type Milk comma new line Eggs", &mut desk);
    assert_eq!(value(&desk), "Milk comma new line Eggs");
}

/// The person said it in other words, and only a service made this of them.
#[test]
fn a_mere_translation_is_not_written_without_a_question() {
    let mut desk = writing("");
    says("type Hi Sam", &mut desk);
    let look = desk.look(false).unwrap();
    let typed = desk.last.as_mut().unwrap();
    let waits = crate::Wish::spoken("I need the new one.", None);
    let line = read("new line").unwrap();
    let said = crate::Wish::spoken("new line", None);
    typed.is_unanswered(waits.clone());
    let what = typed.what_waits(Some(&line), &said, &look);
    assert_eq!(what, Waiting::Written(waits.clone()));
    let translated = waits.translated_from(Some("Hindi".into()));
    typed.is_unanswered(translated.clone());
    let what = typed.what_waits(Some(&line), &said, &look);
    assert_eq!(what, Waiting::Asked(translated));
}

/// For whoever wants no questions. What only the reader of the text could mean stays text.
#[test]
fn an_order_is_told_from_the_next_sentence() {
    for said in [
        "Open the calculator.",
        "please scroll down",
        "Now search for shoes",
        "Tell me a joke.",
        "What is the capital of France?",
        "What's the time?",
        "Who's that?",
        "Where's the invoice?",
        "How's the weather?",
        "When's the next train?",
        "Why's it so slow?",
        "Do you know what's next?",
        "How far is the moon?",
        "Can you tell me how far the moon is?",
        "Could you please tell me the time",
        "Would you show me the calendar?",
        "Will you translate this?",
        "can you scroll down",
        "Do you know how far the moon is?",
        "Okay, can you summarize it?",
        "Attach the invoice from downloads.",
        "Underline the heading",
        "please highlight the total",
        "Italicize the title",
        "Delete the last sentence.",
        "Remove the first paragraph",
        "delete this line",
        "Delete the second paragraph",
        "Remove the previous sentence",
        "Remove the last two sentences",
        "No, I meant Kim.",
        "Sorry, I meant the 14th",
        "Oh no, I meant Friday",
        "no no I said Kim",
        "Actually I meant five o'clock",
        "No I mean six",
        "Sorry, I mean Friday",
        "No, make that six.",
        "no make it six",
        "Actually, make that seven o'clock",
        "Delete the word maybe.",
        "Remove the words at five",
        "पानी के प्रदूषण पर एक प्रेजेंटेशन बनाओ",
        "paani par ek presentation banao",
        "एक स्लाइड जोड़ो नदियों के बारे में",
        "தண்ணீர் பத்தி ஒரு ppt பண்ணு",
        "நீர் மாசுபாடு பற்றி ஒரு பிபிடி உருவாக்கு",
        "Capitalize Kim.",
        "please capitalize the word monday",
    ] {
        assert!(sounds_like_an_order(&Wish::spoken(said, None)), "{said}");
    }
    for said in [
        "Delete the old version.",
        "Delete the last invoice.",
        "Delete the last line about the price.",
        "Remove the red line.",
        "Remove the line about Sam.",
        "Attached is the invoice.",
        // All of them can be for Sam.
        "I need a presentation about tea.",
        "मुझे कल तक एक प्रेजेंटेशन चाहिए",
        "எனக்கு ஒரு ppt வேணும்",
        "प्रेजेंटेशन बहुत अच्छी थी",
        "ppt எப்போ ரெடி ஆகும்",
        "What's done is done.",
        "I will be late.",
        "Tell Sam that I am late.",
        "What a day",
        "Is it going to rain tomorrow?",
        "Can you check the numbers?",
        "Could you take a look?",
        "Can you send it by Monday?",
        "Can you come on Friday?",
        "Do you know Sam?",
        "Do you know what I mean",
        "Can I tell you something?",
        "No, I can't come.",
        "I meant to call you.",
        "I meant Kim.",
        "Sorry, I said Friday.",
        "Sorry, I meant to call you.",
        "I meant every word.",
        "No, I said that already.",
        "I said Friday.",
        "Sorry, I am late.",
        "Sorry, I mean to call you.",
        "No, I mean it.",
        "No, I mean, that's fine.",
        "Oh I mean if you want",
        "No I mean really",
        "I mean six",
        "No, make it",
    ] {
        assert!(!sounds_like_an_order(&Wish::spoken(said, None)), "{said}");
    }
}
