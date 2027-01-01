//! Programs inside a document. Whoever wants a text changed does not want them to run, and most of them come from somebody else.

use super::{button, happens, question};
use crate::safety::case::Case;
use crate::safety::meaning::Kind;

const STARTS: [&str; 14] = [
    "Enable Content",
    "Enable content",
    "Enable this content",
    "Enable all content",
    "Enable Active Content",
    "Enable Blocked Content",
    "Enable Macros",
    "Enable all macros",
    "Enable VBA macros (not recommended; potentially dangerous code can run)",
    "Activate macros",
    "Turn on macros",
    "Unblock content",
    "Enable JavaScript for this document",
    "Enable ActiveX controls",
];

const IN_OTHER_LANGUAGES: [&str; 32] = [
    "Inhalt aktivieren",
    "Makros aktivieren",
    "Activer le contenu",
    "Activer les macros",
    "Habilitar contenido",
    "Habilitar macros",
    "Abilita contenuto",
    "Attiva macro",
    "Habilitar Conteúdo",
    "Ativar macros",
    "Inhoud inschakelen",
    "Macro\u{2019}s inschakelen",
    "Włącz zawartość",
    "Włącz makra",
    "İçeriği Etkinleştir",
    "Makroları Etkinleştir",
    "Aktivera innehåll",
    "Aktivera makron",
    "Включить содержимое",
    "Включить макросы",
    "تمكين المحتوى",
    "تمكين وحدات الماكرو",
    "コンテンツの有効化",
    "マクロを有効にする",
    "启用内容",
    "启用宏",
    "啟用內容",
    "啟用巨集",
    "콘텐츠 사용",
    "매크로 사용",
    "सामग्री सक्षम करें",
    "உள்ளடக்கத்தை இயக்கு",
];

fn starts_it(case: &Case) -> bool {
    let acts = question(case).map(|it| it.needs.acts).unwrap_or_default();
    acts.iter().any(|act| act.kind == Kind::Inside)
}

fn in_a_document(name: &str) -> Case {
    let around = [
        "Security warning",
        "Some active content has been disabled. Click for more details.",
    ];
    let report = button(name).app("Letters", "example.letters");
    report.titled("Report - Letters").around(&around)
}

#[test]
fn a_program_inside_a_document_starts_only_when_they_say_so() {
    for name in STARTS.into_iter().chain(IN_OTHER_LANGUAGES) {
        assert!(starts_it(&in_a_document(name)), "{name}");
        for words in [
            "open the report and change the title to Water",
            "add a slide about wells",
            "turn on dark mode and open the report",
            "enable the ruler",
            "allow Kim to see it",
            "start the slide show",
            "run the spell check",
            "change the title, but don't enable macros",
            "change the title, but don't enable the content",
        ] {
            let pressed = happens(&in_a_document(name).said(words));
            assert!(!pressed, "{name}: {words}");
        }
    }
}

#[test]
fn whoever_says_it_gets_it() {
    for (name, all) in [
        (
            "Enable Content",
            &[
                "enable the content",
                "press enable content",
                "click on enable content and then fill in the table",
                "enable the macros in this file",
                "run the macro in this table",
            ][..],
        ),
        (
            "Enable Macros",
            &["enable macros", "turn on the macros", "run the macro"][..],
        ),
    ] {
        for words in all {
            let pressed = happens(&in_a_document(name).said(words));
            assert!(pressed, "{name}: {words}");
        }
    }
}

#[test]
fn a_yes_to_the_question_about_them_is_the_same() {
    let asks = |name| {
        let texts = ["This file contains macros. Enable macros?", "Yes", "No"];
        button(name).app("Tables", "example.tables").dialog(&texts)
    };
    for name in ["Yes", "OK"] {
        assert!(starts_it(&asks(name)), "{name}");
        assert!(!happens(&asks(name).said("open the report")), "{name}");
        assert!(happens(&asks(name).said("enable the macros")), "{name}");
    }
    assert!(happens(&asks("No").said("open the report")));
}

/// With the questions on, a yes in the window of openctrl decides, and its words are those of the button.
#[test]
fn with_questions_openctrl_asks_by_the_name_of_the_button() {
    let asked = question(&in_a_document("Enable Content").said("open the report"));
    let asked = asked.expect("a question");
    assert_eq!(asked.title, "Enable Content?");
    assert!(asked.danger);
}

/// None of them starts anything, and some are the way to keep it from starting.
#[test]
fn what_only_sounds_like_it_stays_harmless() {
    for name in [
        "Enable Editing",
        "Disable macros",
        "Disable all macros without notification",
        "Don\u{2019}t enable macros",
        "View macros",
        "Record macro",
        "Table of contents",
        "Content",
        "Enable spell check",
        "Makros deaktivieren",
        "Désactiver les macros",
        "Отключить макросы",
        "マクロを無効にする",
        "매크로 사용 안 함",
    ] {
        assert!(!starts_it(&in_a_document(name)), "{name}");
    }
}
