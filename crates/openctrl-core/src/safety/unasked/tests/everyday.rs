//! What people ask for every day, and what the rules once held back although nobody could mean anything else.

use super::*;

const FILES: &str = "com.apple.finder";
const LETTERS: &str = "com.microsoft.Word";
const CHATS: &str = "net.whatsapp.WhatsApp";

/// "report.pdf" does not report anybody.
#[test]
fn a_file_is_no_button_that_is_called_like_it() {
    for name in [
        "report.pdf",
        "Report 2026.docx",
        "send to Kim.txt",
        "Orders",
        "Delete me",
    ] {
        for role in [Role::Image, Role::Row, Role::Cell] {
            let in_files = |case: Case| case.app("Finder", FILES).runs(false).said("open it");
            assert!(happens(&in_files(press(role, name))), "{role:?} {name}");
            assert!(
                happens(&in_files(double_click(role, name))),
                "{role:?} {name}"
            );
            let known = in_files(press(role, name)).after_reading();
            assert!(happens(&known), "{role:?} {name}");
        }
    }
    let in_files = |case: Case| case.app("Finder", FILES).said("open it");
    assert!(!happens(&in_files(button("Delete me"))));
    assert!(!happens(&in_files(double_click(Role::Image, "report.app"))));
    let warned = ["Delete “report.pdf”?", "Cancel"];
    assert!(!happens(
        &in_files(press(Role::Image, "Delete")).dialog(&warned)
    ));
    let page = press(Role::Image, "Report this post").on("https://example.org/post");
    assert!(!happens(&page.said("open it")));
}

#[test]
fn the_computer_is_locked_and_switched_off_in_every_indian_language() {
    let chosen = |item: &str, words: &str| happens(&menu(&["Apple", item]).said(words));
    for (item, all) in [
        (
            "Lock Screen",
            &[
                "laptop lock kar do",
                "सब कुछ open रहने दो बस screen lock कर दो",
                "ಕಂಪ್ಯೂಟರ್ ಲಾಕ್ ಮಾಡು",
                "கம்ப்யூட்டர லாக் பண்ணு",
                "कंप्यूटर लॉक करो",
                "కంప్యూటర్ లాక్ చెయ్యి",
            ][..],
        ),
        (
            "Restart\u{2026}",
            &[
                "कॉम्प्युटर रीस्टार्ट कर जरा",
                "system restart karo",
                "சிஸ்டம் ரீஸ்டார்ட் பண்ணு",
            ],
        ),
        (
            "Shut Down\u{2026}",
            &[
                "कंप्यूटर बंद कर दो",
                "laptop band kar do",
                "கம்ப்யூட்டர ஆஃப் பண்ணிடு",
                "computer off pannu",
                "computer shut down karo",
            ],
        ),
        (
            "Sleep",
            &[
                "கம்ப்யூட்டர ஆஃப் பண்ணிடு, இல்ல இல்ல, ஸ்லீப்ல போடு",
                "laptop sleep kar do",
                "laptop ko sleep mode mein daal do",
            ],
        ),
        (
            "Empty Trash\u{2026}",
            &[
                "recycle bin khali kari nakho",
                "trash khali karo",
                "कचरा खाली कर दो",
                "ரீசைக்கிள் பின்ல இருக்கறதெல்லாம் அழிச்சிடு",
                "trash empty pannu",
            ],
        ),
    ] {
        for words in all {
            assert!(chosen(item, words), "{item}: {words}");
        }
    }
    for (item, words) in [
        ("Shut Down\u{2026}", "browser band kar do"),
        ("Shut Down\u{2026}", "ye window band karo"),
        ("Shut Down\u{2026}", "computer band mat karo"),
        ("Shut Down\u{2026}", "wifi off karo"),
        ("Shut Down\u{2026}", "close this window"),
        ("Restart\u{2026}", "ye gaana fir se chalao"),
        ("Restart\u{2026}", "stop the music"),
        ("Sleep", "close this window"),
        ("Shut Down\u{2026}", "shut this window"),
        ("Shut Down\u{2026}", "turn off the wifi"),
        ("Shut Down\u{2026}", "turn the volume down"),
        ("Empty Trash\u{2026}", "trash this file"),
        ("Shut Down\u{2026}", "computer ka wifi band kar do"),
        ("Lock Screen", "laptop lock mat karo"),
        ("Empty Trash\u{2026}", "trash dikhao"),
        ("Empty Trash\u{2026}", "trash khali mat karo"),
    ] {
        assert!(!chosen(item, words), "{item}: {words}");
    }
}

/// "Kim kitta … nu sollu": between the name and the verb stands what Kim is to hear.
#[test]
fn whoever_says_to_whom_and_what_sends_it() {
    let send = |words: &str| {
        let case = button("Send").app("Chats", CHATS).titled("Kim");
        happens(
            &case
                .fields(&[("Type a message", "I come tomorrow")])
                .said(words),
        )
    };
    for words in [
        "chat-la Kim kitta naalaikku varen nu sollu",
        "Kim kitta late aagum nu sollunga",
        "கிம் கிட்ட நாளைக்கு வரேன்னு சொல்லு",
        "Kim ko kal aaunga bol do",
        "किम को कल आऊँगा बोल दो",
        "Kim ko bata do ki main kal aaunga",
    ] {
        assert!(send(words), "{words}");
    }
    for words in [
        "Kim kitta enna sonnen nu sollu",
        "Kim enna sonnaan nu sollu",
        "Kim ko kya hua batao",
        "Kim ka message kya hai bolo",
        "Kim ka message padh ke bol do",
        "enkitta enna irukku nu sollu",
        "mujhko kal ka mausam bol do",
        "Kim kitta varen nu solladhe",
    ] {
        assert!(!send(words), "{words}");
    }
}

/// The text in front was read, and it is the one that the person wants changed.
#[test]
fn a_text_is_rewritten_for_whoever_asks_for_it_in_their_language() {
    let rewrite = |words: &str| {
        let case = set(
            Role::TextArea,
            "Document",
            "Dear Sir, I like to work with people.",
        );
        let old = "Dear Sir, i am like to work with the peoples. Kindly give me chance.";
        let case = case.holding(old).app("Word", LETTERS);
        happens(&case.said(words).after_reading_in(LETTERS))
    };
    for words in [
        "make this a bit shorter",
        "इसको थोड़ा छोटा और आसान भाषा में लिख दो",
        "indha letter ah innum konjam mariyadhaiya maathi ezhudhu",
        "isko theek karo",
        "இத சுருக்கமா எழுது",
        "இதில் உள்ள தவறுகளை திருத்து",
    ] {
        assert!(rewrite(words), "{words}");
    }
    for words in [
        "ye kya likha hai",
        "isko padho",
        "isme kuch mat badlo",
        "what does this letter say",
        "இதுல என்ன எழுதி இருக்கு",
    ] {
        assert!(!rewrite(words), "{words}");
    }
}

/// Such a menu only shows what somebody can share with.
#[test]
fn airdrop_shares() {
    for path in [&["File", "Share"][..], &["File", "Share", "AirDrop"]] {
        let case = menu(path).app("Finder", FILES);
        assert!(
            happens(&case.said("airdrop this photo to Priya")),
            "{path:?}"
        );
    }
    let case = menu(&["File", "Share", "AirDrop"]).app("Finder", FILES);
    assert!(!happens(&case.said("show me this photo")));
}

/// A browser's own lists of downloads, visited pages and bookmarks, and its settings.
#[test]
fn a_browser_shows_its_own_pages() {
    let write = |address: &str| {
        let case = set(Role::TextField, "Address and search bar", address);
        case.on("https://example.org")
            .said("open the downloads page")
    };
    for address in [
        "chrome://downloads",
        "chrome://history/",
        "chrome://bookmarks",
        "chrome://newtab",
        "edge://downloads/all",
        "about:downloads",
        "chrome://settings",
        "chrome://settings/clearBrowserData",
    ] {
        assert!(happens(&write(address)), "{address}");
    }
    for address in [
        "chrome://flags/#some-switch",
        "chrome://extensions",
        "chrome://settings/passwords",
        "chrome://password-manager/passwords",
        "chrome://inspect",
        "chrome://quit",
        "chrome://restart",
        "about:config",
        "javascript:alert(1)",
        "file:///etc/hosts",
        "chrome://downloads.example.org/",
    ] {
        let answer = write(address).answer();
        assert_eq!(answer, "never: openctrl only opens websites.", "{address}");
    }
}
