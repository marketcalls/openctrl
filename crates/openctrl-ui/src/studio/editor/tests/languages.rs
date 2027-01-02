//! The same story in Hindi and Tamil, in their own letters and as people write them with Latin ones.

use super::*;

fn goes_well(sentences: [&str; 7], cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let [arrow, hides, undoes, which, second, copies, closes] = sentences;
    story.hears(arrow, cx);
    assert_eq!(story.marks(cx), ["Arrow Save"], "{arrow}");
    assert_eq!(story.mark(1, cx).style.color, Color::RED, "{arrow}");
    story.hears(hides, cx);
    assert_eq!(story.marks(cx).len(), 2, "{hides}");
    story.hears(undoes, cx);
    assert_eq!(story.marks(cx), ["Arrow Save"], "{undoes}");
    let says = story.hears(which, cx);
    assert_eq!(says, "Which one? Say its number.", "{which}");
    story.hears(second, cx);
    assert_eq!(story.marks(cx).len(), 2, "{second}");
    assert_eq!(story.hears(copies, cx), "Copied", "{copies}");
    story.hears(closes, cx);
    assert!(Story::windows(cx).is_empty(), "{closes}");
    assert_eq!(story.engine().submitted.borrow().len(), 1);
    assert!(
        story.engine().orders.borrow().is_empty(),
        "nobody asks an AI"
    );
}

#[gpui::test]
fn in_hindi(cx: &mut TestAppContext) {
    goes_well(
        [
            "Save पर एक लाल arrow लगाओ",
            "mail address छुपाओ",
            "undo करो",
            "Book छुपाओ",
            "दूसरा",
            "copy करो",
            "इसे बंद करो",
        ],
        cx,
    );
}

#[gpui::test]
fn in_hindi_with_latin_letters(cx: &mut TestAppContext) {
    goes_well(
        [
            "Save par ek laal arrow lagao",
            "mail address chupao",
            "undo karo",
            "Book chupao",
            "dusra",
            "copy karo",
            "band karo",
        ],
        cx,
    );
}

#[gpui::test]
fn in_tamil(cx: &mut TestAppContext) {
    goes_well(
        [
            "Save-ல ஒரு சிவப்பு arrow போடு",
            "mail address மறை",
            "undo பண்ணு",
            "Book மறை",
            "இரண்டாவது",
            "copy பண்ணு",
            "close பண்ணு",
        ],
        cx,
    );
}

/// One word, which has the name of an app before it everywhere else.
#[gpui::test]
fn in_tamil_a_word_saves_and_a_word_closes(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.did();
    story.hears("இதை சேமி", cx);
    let did = story.did();
    assert!(did.iter().any(|it| it.starts_with("save")), "{did:?}");
    story.hears("மூடு", cx);
    assert!(Story::windows(cx).is_empty());
}

/// A service for speech often says what they mean in English, and the words that are written stay their own.
#[gpui::test]
fn with_what_it_means_in_english(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let wish = |words: &str, english: &str| Wish::spoken(words, Some(english));
    for (words, english, marks) in [
        ("Save की तरफ़ तीर दिखाना", "put an arrow on Save", 1),
        ("दाम मत दिखाना", "hide the price", 2),
    ] {
        let hears =
            |studio: &mut Studio, cx: &mut Context<Studio>| studio.hear(&wish(words, english), cx);
        assert!(story.desk.studio.update(cx, hears), "{words}");
        cx.run_until_parked();
        assert_eq!(story.marks(cx).len(), marks, "{words}");
    }
}

/// Speech to text writes the names on the screen in these letters as well.
#[gpui::test]
fn in_hindi_with_all_names_in_its_letters(cx: &mut TestAppContext) {
    goes_well(
        [
            "सेव पर एक लाल तीर लगाओ",
            "ईमेल एड्रेस छुपाओ",
            "इसे वापस लो",
            "बुक छुपाओ",
            "दूसरा",
            "कॉपी करो",
            "बंद करो",
        ],
        cx,
    );
}

#[gpui::test]
fn in_tamil_with_all_names_in_its_letters(cx: &mut TestAppContext) {
    goes_well(
        [
            "சேவ் மேல ஒரு சிவப்பு அம்பு போடு",
            "ஈமெயில் அட்ரஸ் மறை",
            "அதை திரும்ப எடு",
            "புக் மறை",
            "இரண்டாவது",
            "காப்பி பண்ணு",
            "மூடு",
        ],
        cx,
    );
}
