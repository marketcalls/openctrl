//! What Windows and its apps do in a way of their own.

use super::around::language;
use super::kind::{Part, is_window_button};
use super::page::overlap;
use super::tree::{Node, above, is_usable, takes_text};
use crate::seen::words::STAND_IN;
use openctrl_core::screen::{Place, Role};

/// Whether the app has prepared what is in its window for others. Some do that only once somebody has asked, and show an empty
/// page or nothing but the buttons in the corner until then.
pub fn is_ready(nodes: &[Node], browser: bool) -> bool {
    let mut pages = (0..nodes.len()).filter(|&it| nodes[it].part == Part::Page);
    if browser || nodes.iter().any(|it| it.part == Part::Page) {
        return pages.any(|it| nodes[it].end > it + 1);
    }
    let tells = |role| is_usable(role) || matches!(role, Role::Text | Role::Heading | Role::Row);
    nodes
        .iter()
        .any(|it| tells(it.role) && !is_window_button(&it.name))
}

/// Whether the app asks something now that it did not ask `before`. Many apps of today draw their question inside the window, and
/// Windows knows nothing of it.
pub fn asks_anew(before: &[Node], now: &[Node]) -> bool {
    let is_question = |nodes: &[Node], it: usize| {
        let mut inside = nodes[it..nodes[it].end].iter();
        nodes[it].part == Part::Dialog && inside.any(|it| it.role == Role::Button)
    };
    let count = |nodes: &[Node], name: &str| {
        let called_so = (0..nodes.len()).filter(|&it| nodes[it].name == name);
        called_so.filter(|&it| is_question(nodes, it)).count()
    };
    let mut names = now.iter().map(|it| it.name.as_str());
    names.any(|name| count(now, name) > count(before, name))
}

/// Whether the value of a document can be the address of a page. The text of a letter can be anything, but not that.
pub fn looks_like_an_address(value: &str) -> bool {
    let Some((scheme, rest)) = value.split_once(':') else {
        return false;
    };
    let known = |it: char| it.is_ascii_alphanumeric() || matches!(it, '+' | '-' | '.');
    scheme.len() > 1
        && scheme.starts_with(|it: char| it.is_ascii_alphabetic())
        && scheme.chars().all(known)
        && !rest.is_empty()
        && !rest.contains(char::is_whitespace)
}

/// Browsers show the frame that a page puts around another page as a page too, but one that has no address and holds only the
/// other one. That is no page that nobody knows. `frames` are the positions of all that said so.
pub fn leave_out_frames(nodes: &mut [Node], frames: &[usize]) {
    for &frame in frames {
        let is_known = |it: &Node| it.part == Part::Page && it.address.is_some();
        if nodes
            .iter()
            .any(|it| it.parent == Some(frame) && is_known(it))
        {
            nodes[frame].part = Part::Plain;
        }
    }
}

/// One of the headings that lead to a page of the settings, and which one of how many it says it is.
#[derive(Clone, Debug)]
pub struct Step {
    pub name: String,
    pub position: i32,
    pub of: i32,
}

/// Such as `Settings > System > Display`. Only `Settings` if one of the headings is missing, as in a narrow window, because
/// then nobody knows which page it is.
pub fn way_down(window: &str, steps: &[Step]) -> String {
    let count = i32::try_from(steps.len()).unwrap_or(0);
    let mut positions = (1..).zip(steps);
    let is_whole = positions.all(|(position, it)| it.position == position && it.of == count);
    if !is_whole || steps.iter().any(|it| it.name.trim().is_empty()) {
        return window.into();
    }
    // The name of a printer must not look like two headings.
    let plain = |it: &Step| it.name.trim().replace(['>', '\u{203a}', '\\'], "/");
    let names = std::iter::once(window.to_string()).chain(steps.iter().map(plain));
    names.collect::<Vec<_>>().join(" > ")
}

/// What the settings of Windows 10 say about one of their things. Its parent comes before it.
#[derive(Clone, Debug)]
pub struct Said {
    pub parent: Option<usize>,
    pub class: String,
    pub id: String,
    pub name: String,
    pub chosen: bool,
}

/// The same as [`way_down`] for Windows 10. It has no such headings, but a list on the left with the category above it and the
/// page beside it, or a page of its own without a list. Only `Settings` if not all of it fits together.
pub fn older_way_down(window: &str, said: &[Said]) -> String {
    let is = |it: usize, class: &str, id: &str| said[it].class == class && said[it].id == id;
    let only = |class: &str, id: &str| -> Vec<usize> {
        let all = 0..said.len();
        all.filter(|&it| is(it, class, id)).collect()
    };
    let beside = |list: usize| {
        let is_beside = move |it: &usize| said[*it].parent == said[list].parent;
        let above = (0..list).rev().find(is_beside)?;
        let page = (list + 1..said.len()).find(is_beside)?;
        let heading = (page + 1..said.len()).find(|&it| said[it].parent == Some(page))?;
        let mut chosen = (list..page).filter(|&it| said[it].chosen);
        let (chosen, more) = (chosen.next()?, chosen.next());
        let fits = more.is_none()
            && is(above, "TextBlock", "")
            && is(page, "LandmarkTarget", "")
            && is(heading, "TextBlock", "")
            && said[heading].name == said[chosen].name;
        fits.then(|| vec![above, heading])
    };
    let lists = only("ListView", "PagesListView");
    let titles = only("TextBlock", "pageTitle");
    let way = match (titles.as_slice(), lists.as_slice()) {
        ([title], []) => vec![*title],
        ([], [list]) => beside(*list).unwrap_or_default(),
        _ => Vec::new(),
    };
    let of = i32::try_from(way.len()).unwrap_or(0);
    let step = |(position, it): (i32, usize)| Step {
        name: said[it].name.clone(),
        position,
        of,
    };
    let steps: Vec<_> = (1..).zip(way).map(step).collect();
    way_down(window, &steps)
}

/// Such as `User Accounts > Manage Accounts`. The window itself is only called like the last step, and a folder could be called
/// so too. `address` is what the bar at the top of the old control panel says. Nothing if that is the way to a folder.
pub fn way_to_page(address: &str) -> Option<String> {
    let (_, way) = address.split_once([':', '：'])?;
    let is_folder = way.contains(':') || way.trim_start().starts_with("\\\\");
    // The first one is the control panel itself.
    let (_, pages) = way.split_once('\\').filter(|_| !is_folder)?;
    let pages: Vec<_> = pages.split('\\').map(str::trim).collect();
    Some(pages.join(" > "))
}

/// The names that the makers of the app gave to what a person can use in it. Everything else is in the language of whoever
/// wrote it: what stands on a page or in a list, and the titles of pages and documents.
pub fn own_names(nodes: &[Node], browser: bool) -> Vec<&str> {
    let is_of_others = |it: usize| {
        let is_page = nodes[it].part == Part::Page;
        is_page || browser && holds_bookmarks(&nodes[it])
    };
    // The tabs of a ribbon or of a page of settings cannot be closed one by one, and those were named by the makers.
    let is_title = |it: usize| {
        let mut inside = nodes[it + 1..nodes[it].end].iter();
        nodes[it].role == Role::Tab && (browser || inside.any(|it| it.role == Role::Button))
    };
    let own = (0..nodes.len()).filter(|&it| {
        let role = nodes[it].role;
        is_usable(role)
            && !takes_text(role)
            && role != Role::Link
            && !is_title(it)
            // These have their names from openctrl.
            && !(browser && is_window_button(&nodes[it].name))
            && !above(nodes, it).any(is_of_others)
    });
    own.map(|it| nodes[it].name.as_str()).collect()
}

/// Only in an English browser. In another one they can only add to the doubt.
fn holds_bookmarks(node: &Node) -> bool {
    let name = node.name.to_lowercase();
    let mut words = name.split(|c: char| !c.is_alphabetic());
    let called = |it| matches!(it, "bookmarks" | "favorites" | "favourites");
    node.part == Part::Toolbar && words.any(called)
}

/// Whether an app is in English, by the names of its menus and buttons. Windows itself does not tell.
///
/// `computer` is whether Windows is in English. Then most apps are too, and one good sign is enough.
pub fn is_english(names: &[&str], computer: bool) -> bool {
    let mut signs: Vec<String> = Vec::new();
    for word in names
        .iter()
        .flat_map(|it| it.split(|c: char| !c.is_alphabetic()))
    {
        let word = word.to_lowercase();
        if OTHERS.split_whitespace().any(|it| it == word) {
            return false;
        }
        if ENGLISH.split_whitespace().any(|it| it == word) && !signs.contains(&word) {
            signs.push(word);
        }
    }
    let enough = signs.len() >= if computer { 1 } else { 3 };
    enough && language("en", names.iter().copied()).is_some()
}

/// Whether a new text for this field has to be typed over the old one, although the field lets itself be set.
///
/// The fields for messages on web pages are often no real fields but a part of the page that can be written in. Setting one
/// changes what a person sees, and the page itself never hears of it. Then Send sends the old text. Nobody can tell them from
/// real ones with several lines, so all of these are typed into.
///
/// Not with a line break or a tab. No key makes one everywhere without sending the message or running something.
pub fn is_typed_over(role: Role, on_page: bool, text: &str) -> bool {
    misses_a_change(role, on_page) && !text.contains(is_key)
}

/// Whether the page may never hear of a text that was only set.
pub fn misses_a_change(role: Role, on_page: bool) -> bool {
    role == Role::TextArea && on_page
}

fn is_key(it: char) -> bool {
    it.is_control() || matches!(it, '\u{2028}' | '\u{2029}')
}

/// The text in two parts. The first one can be set and the last one typed, so that the page hears of all of it. That one is as
/// short as it can be without taking a letter apart: an emoji or a letter of another script can be several characters, but
/// nothing belongs to the one before a plain letter. A space goes along, because a page may drop it at the end. Nothing if there
/// is nothing to type at the end.
pub fn last_letters(text: &str) -> Option<(&str, &str)> {
    let text = text.trim_end_matches(is_break);
    let is_space = |it: char| it.is_whitespace() && !is_key(it);
    let mut letters = text.char_indices().rev().peekable();
    let (mut start, mut is_seen) = (text.len(), false);
    while let Some((at, letter)) = letters.next() {
        if is_key(letter) {
            break;
        }
        start = at;
        is_seen |= !is_space(letter);
        let follows_a_space = letters.peek().is_some_and(|(_, it)| is_space(*it));
        let is_apart = letter.is_ascii_alphanumeric() || is_space(letter);
        if is_seen && is_apart && !follows_a_space {
            break;
        }
    }
    is_seen.then(|| text.split_at(start))
}

fn is_break(it: char) -> bool {
    matches!(it, '\r' | '\n' | '\u{2028}' | '\u{2029}')
}

/// Whether what is selected is all of the text. A page counts its line breaks and pictures now this way and now that.
pub fn is_all(text: &str, selected: &str) -> bool {
    let letters = |text: &str| -> String {
        let letters = text.chars();
        letters
            .filter(|it| !it.is_whitespace() && *it != STAND_IN)
            .collect()
    };
    letters(selected) == letters(text)
}

/// Whether both have the same lines. Between two of them, one page has an empty line and another one has none.
pub fn has_same_lines(text: &str, other: &str) -> bool {
    let lines = |text: &str| -> Vec<String> {
        let lines = text.split(is_break).filter(|line| !is_all("", line));
        lines.map(String::from).collect()
    };
    let (lines, others) = (lines(text), lines(other));
    lines.len() == others.len() && lines.iter().zip(&others).all(|(a, b)| is_all(a, b))
}

/// A text that Windows was asked for with a limit of `most`, with the sign for "cut" if there can be more of it. Without that sign
/// the rules and the AI take it for all of the text, and what comes after it could get lost without a question.
///
/// Windows counts in halves of characters and says nothing of what it leaves out. An emoji has two halves.
pub fn up_to(text: String, most: usize) -> String {
    // Some apps leave out an emoji of which only one half has room.
    if text.encode_utf16().count() + 1 < most {
        return text;
    }
    format!("{}\u{2026}", text.trim_end_matches('\u{fffd}'))
}

/// The part of the window that turns with the wheel, as far as a person sees it: the page, or else the list or the text in the
/// middle. The bars of a browser take a good part of a small screen. Whoever counts them in scrolls so far that lines get lost.
pub fn scrolled_part(nodes: &[Node], window: Place) -> Place {
    let middle = Place {
        x: window.x + window.width / 2.0,
        y: window.y + window.height / 2.0,
        width: 1.0,
        height: 1.0,
    };
    // A small part is one of many in something larger that scrolls.
    let seen = |it: &Node| {
        overlap(it.place, middle)?;
        overlap(it.place, window).filter(|it| it.height >= window.height / 3.0)
    };
    let first = |is_it: fn(&Node) -> bool| nodes.iter().filter(|it| is_it(it)).find_map(seen);
    let holds_more = |it: &Node| matches!(it.role, Role::List | Role::Table | Role::TextArea);
    let page = first(|it| it.part == Part::Page);
    page.or_else(|| first(holds_more)).unwrap_or(window)
}

/// Words that stand on buttons and in menus only in English. "File", "Home", "Help", "Options" and "OK" are used in other
/// languages too.
const ENGLISH: &str = "add apply back browse cancel clear close copy cut delete edit find forward insert more new next open \
    paste previous print refresh remove rename replace save search select send settings share show sign tools undo view window \
    yes";

/// The same in other languages that write with the same letters. One of them is enough to doubt it.
const OTHERS: &str = "abbrechen bearbeiten datei ansicht speichern schließen einstellungen suchen senden weiter löschen \
    annuler fichier édition affichage enregistrer fermer paramètres rechercher envoyer suivant supprimer \
    cancelar archivo editar ver guardar cerrar configuración buscar enviar siguiente eliminar \
    arquivo exibir salvar fechar configurações pesquisar avançar ficheiro excluir \
    annulla modifica visualizza salva chiudi impostazioni cerca invia avanti elimina \
    annuleren bewerken beeld opslaan sluiten instellingen zoeken verzenden volgende verwijderen \
    anuluj plik zapisz zamknij usuń avbryt spara lagre slett radera annuller gem peruuta tallenna iptal kaydet sil \
    storno zrušit uložit mégse mentés anulare salvare batal simpan lihat hapus kirim tutup bantuan";

#[cfg(test)]
mod tests {
    use super::super::page::inner_pages;
    use super::super::tree::tests::tree;
    use super::*;
    use crate::seen::words::cut;
    use openctrl_core::screen::Unreadable;

    #[test]
    fn a_page_without_anything_in_it_is_not_ready() {
        let ready = |drawing| is_ready(&tree(drawing), false);
        assert!(!ready("group Window\n  page Mail\n  button Close window"));
        assert!(ready("group Window\n  page Mail\n    text Hello"));
        assert!(!ready(
            "group Window\n  button Close window\n  button Minimize window"
        ));
        assert!(ready("group Window\n  button Close window\n  button Send"));
        let browser = tree("group Window\n  button Reload");
        assert!(!is_ready(&browser, true));
    }

    #[test]
    fn a_message_on_a_web_page_is_typed_so_that_the_page_hears_of_it() {
        assert!(is_typed_over(Role::TextArea, true, "I will come at six"));
        // An emoji and other letters are typed like all others.
        assert!(is_typed_over(Role::TextArea, true, "Grüße 👍"));
        // Return could send the first half, and Tab could go to the button beside it.
        for text in ["One\nTwo", "One\r\nTwo", "One\tTwo", "One\u{2028}Two"] {
            assert!(!is_typed_over(Role::TextArea, true, text), "{text:?}");
        }
        // A line in a form tells its page, and so does an app that is no page.
        assert!(!is_typed_over(Role::TextField, true, "Sam"));
        assert!(!is_typed_over(Role::TextArea, false, "Dear Sam"));
    }

    #[test]
    fn of_a_text_with_several_lines_only_the_end_is_typed() {
        for (text, set, typed) in [
            (
                "Hi Sam\nI will come at six",
                "Hi Sam\nI will come at si",
                "x",
            ),
            ("Hi Sam\r\nSee you.", "Hi Sam\r\nSee yo", "u."),
            // Many fields end with an empty line of their own.
            ("Hi Sam\nSee you\n\n", "Hi Sam\nSee yo", "u"),
            // A page may drop a space at the end.
            ("Hi Sam\nI will come at 6", "Hi Sam\nI will come at", " 6"),
            ("Hi Sam\nI will come at  6", "Hi Sam\nI will come at", "  6"),
            // No letter is taken apart.
            ("Hi\nok👍🏽", "Hi\no", "k👍🏽"),
            ("Hi\nSee you 👍🏽", "Hi\nSee you", " 👍🏽"),
            ("Hi\ncafe\u{301}", "Hi\ncaf", "e\u{301}"),
            ("नमस्ते\nमैं कल आऊँगा कि", "नमस्ते\nमैं कल आऊँगा", " कि"),
            ("你好\n明天见", "你好\n", "明天见"),
            ("One\nA", "One\n", "A"),
            ("Hello", "Hell", "o"),
            ("A", "", "A"),
        ] {
            assert_eq!(last_letters(text), Some((set, typed)), "{text:?}");
            assert!(!typed.contains(is_key));
        }
        // Tab could go to the button beside it.
        for text in ["", "\n", "  ", "One\t", "One\n  "] {
            assert_eq!(last_letters(text), None, "{text:?}");
        }
    }

    #[test]
    fn a_page_may_have_empty_lines_of_its_own_but_none_may_be_lost() {
        let text = "Hi Sam\nI will come at six";
        for same in [
            text,
            "Hi Sam\r\n\r\nI will come at\u{a0}six\n",
            "Hi Sam\u{2028}I will come at six",
        ] {
            assert!(has_same_lines(text, same), "{same:?}");
        }
        for other in [
            "",
            "Hi SamI will come at six",
            "Hi Sam\nI will come at si",
            "Hi Sam\nI will come\nat six",
        ] {
            assert!(!has_same_lines(text, other), "{other:?}");
        }
    }

    #[test]
    fn all_of_a_text_is_selected_also_if_the_page_counts_its_lines_in_another_way() {
        assert!(is_all("Dear Sam\n\nHello \u{fffc}", "Dear Sam\r\nHello"));
        assert!(is_all("Dear\u{a0}Sam", "Dear Sam\n"));
        assert!(is_all("", ""));
        for part in ["", "Dear", "Sam", "Dear Sam and Kim"] {
            assert!(!is_all("Dear Sam", part), "{part}");
        }
    }

    #[test]
    fn a_text_that_windows_has_cut_never_looks_complete() {
        assert_eq!(up_to("Dear Sam".into(), 20), "Dear Sam");
        assert_eq!(up_to("Dear Sam".into(), 8), "Dear Sam…");
        // Half of an emoji is none.
        assert_eq!(up_to("Hi 👍👍".into(), 8), "Hi 👍👍…");
        assert_eq!(up_to("Hi 👍\u{fffd}".into(), 6), "Hi 👍…");
        // Far below the number of characters at which a value is cut for the list.
        let many = up_to("👍".repeat(1050), 2100);
        assert!(many.ends_with('…'));
        assert_eq!(cut(&many, 2000), many);
    }

    #[test]
    fn scrolling_goes_by_what_scrolls_and_not_by_the_whole_window() {
        let place = |y, height| Place {
            x: 0.0,
            y,
            width: 1280.0,
            height,
        };
        let part = |drawing: &str, places: &[(usize, Place)]| {
            let mut nodes = tree(drawing);
            for (index, place) in places {
                nodes[*index].place = *place;
            }
            scrolled_part(&nodes, place(0.0, 692.0))
        };
        // A browser on a laptop at 150 percent. The page inside is no part of its own.
        let browser = "group\n  button Back\n  page News\n    list\n    page Offer";
        let (page, long, small) = (
            place(122.0, 570.0),
            place(122.0, 9000.0),
            place(300.0, 120.0),
        );
        let found = part(
            browser,
            &[(1, place(0.0, 40.0)), (2, page), (3, long), (4, small)],
        );
        assert_eq!(found, page);
        // Some say how long the whole page is.
        assert_eq!(part(browser, &[(2, long)]), page);
        // The page is beside the middle.
        assert_eq!(part(browser, &[(2, place(0.0, 200.0))]), place(0.0, 692.0));
        let mail = "group\n  list Folders\n  list Mails\n  field Search";
        let mails = place(100.0, 500.0);
        assert_eq!(part(mail, &[(1, place(0.0, 90.0)), (2, mails)]), mails);
        // A short list in the middle hardly scrolls by itself.
        assert_eq!(part(mail, &[(2, small)]), place(0.0, 692.0));
    }

    /// A wrong yes would let a button pass whose name the safety rules cannot read.
    #[test]
    fn an_app_counts_as_english_only_with_good_signs() {
        let english = |names: &str, computer| {
            let names: Vec<_> = names.split(", ").collect();
            is_english(&names, computer)
        };
        assert!(english("File, Edit, Format, View, Help", true));
        assert!(english("Don't save, Cancel", true));
        assert!(!english("OK", true));
        assert!(!english("", true));
        // On a computer in another language it takes more.
        assert!(!english("File, Edit, Help", false));
        assert!(english("File, Edit, View, Tools, Help", false));
        // An app in German with a document in English.
        assert!(!english(
            "Datei, Bearbeiten, Ansicht, Edit, View, Open",
            true
        ));
        assert!(!english("Senden, Copy, Paste, Print", false));
        assert!(!english("File, Edit, Lihat, Jendela, Bantuan", true));
        assert!(!english("Файл, Правка, Удалить, Copy", true));
    }

    #[test]
    fn a_question_inside_the_window_is_noticed_and_an_old_one_or_a_note_is_not() {
        let before = tree("group Window\n  area Letter=Dear Sam\n  dialog Tips\n    button Next");
        let asks = |more: &str| {
            let drawing = "group Window\n  area Letter=Dear Sam\n  dialog Tips\n    button Next";
            asks_anew(&before, &tree(&format!("{drawing}\n{more}")))
        };
        assert!(!asks(""));
        assert!(asks(
            "  dialog Save your changes?\n    button Save\n    button Cancel"
        ));
        // Some have no name.
        assert!(asks("  dialog\n    text Save?\n    button Save"));
        assert!(
            !asks("  dialog Saving\n    text 3 of 7"),
            "nobody can answer that"
        );
        assert!(!asks("  button Save"));
        assert!(!asks_anew(&before, &tree("group Window\n  area Letter")));
    }

    /// `tab Name` is a tab.
    fn with_tabs(drawing: &str) -> Vec<Node> {
        let mut nodes = tree(&drawing.replace("tab ", "button tab:"));
        for node in &mut nodes {
            if let Some(name) = node.name.strip_prefix("tab:") {
                (node.name, node.role) = (name.into(), Role::Tab);
            }
        }
        nodes
    }

    const BROWSER: &str = "
group Window
  bar
    button Back
    button Forward
    button Reload
    button Bookmark this tab
  button New Tab
";

    /// As a Windows of 2025 says it. In other languages only the words differ.
    #[test]
    fn a_page_of_the_old_control_panel_is_called_by_the_whole_way_to_it() {
        for (address, way) in [
            (
                "Address: Control Panel\\User Accounts\\User Accounts\\Manage Accounts",
                Some("User Accounts > User Accounts > Manage Accounts"),
            ),
            (
                "Address: Control Panel\\Hardware\\Power Options",
                Some("Hardware > Power Options"),
            ),
            (
                "Adresse\u{a0}: Panneau de configuration\\Comptes d\u{2019}utilisateurs",
                Some("Comptes d\u{2019}utilisateurs"),
            ),
            (
                "地址：控制面板\\用户帐户\\管理帐户",
                Some("用户帐户 > 管理帐户"),
            ),
            ("Address: Control Panel", None),
            // Folders.
            ("Address: C:\\Users\\Sam\\User Accounts", None),
            ("Address: \\\\server\\User Accounts\\2026", None),
            ("Address: Documents", None),
            ("Navigation buttons", None),
            ("", None),
        ] {
            assert_eq!(way_to_page(address).as_deref(), way, "{address}");
        }
    }

    #[test]
    fn the_titles_of_pages_say_nothing_about_the_language_of_the_browser() {
        let tamil = "இன்றைய தமிழ் செய்திகள் மற்றும் வானிலை அறிக்கை";
        for title in [tamil, "Buscar", "Ver todo - Example"] {
            let tab = format!("  tab {title}\n    button Close\n");
            let nodes = with_tabs(&format!("{BROWSER}{}", tab.repeat(3)));
            assert!(is_english(&own_names(&nodes, true), true), "{title}");
            // The same with what the person keeps in the bar for bookmarks.
            for bar in ["Bookmarks", "Favorites bar"] {
                let nodes = with_tabs(&format!("{BROWSER}  bar {bar}\n    button {title}"));
                assert!(is_english(&own_names(&nodes, true), true), "{bar}: {title}");
            }
        }
    }

    /// Otherwise its buttons would pass although nobody can read what they do.
    #[test]
    fn a_browser_in_another_language_does_not_become_english_by_its_pages() {
        let browser = "
group Window
  bar Lesezeichen
    button Open house
  tab View all news - Example
    button Schließen
  tab Search and find
    button Schließen
  button Neuer Tab
  button Close window";
        assert!(!is_english(&own_names(&with_tabs(browser), true), true));
        let silent = "
group Window
  tab View all news - Example
  button Kembali
  button Close window";
        assert!(!is_english(&own_names(&with_tabs(silent), true), true));
    }

    #[test]
    fn documents_in_tabs_have_names_of_their_own_and_the_tabs_of_an_app_do_not() {
        let editor = |title: &str| {
            with_tabs(&format!(
                "group Window\n  tab {title}\n    button Close Tab\n  button Edit\n  button View"
            ))
        };
        assert!(is_english(&own_names(&editor("buscar.txt"), false), true));
        // These were named by the makers of the app.
        let app = with_tabs("group Window\n  tab Datei\n  tab Einfügen\n  button Share");
        assert!(!is_english(&own_names(&app, false), true));
        let app = with_tabs("group Window\n  tab Insert\n  tab Layout\n  button Format");
        assert!(is_english(&own_names(&app, false), true));
    }

    #[test]
    fn a_letter_is_no_address() {
        for page in ["https://example.com/", "about:blank", "file:///C:/a.html"] {
            assert!(looks_like_an_address(page), "{page}");
        }
        for text in [
            "",
            "Dear Sam",
            "Note: call Sam",
            "C:\\Notes",
            "https:",
            "12:30",
        ] {
            assert!(!looks_like_an_address(text), "{text}");
        }
    }

    #[test]
    fn the_settings_say_which_page_is_open_or_nothing() {
        let steps = |names: &[&str]| -> Vec<Step> {
            let of = names.len() as i32;
            let step = |(name, position): (&&str, i32)| Step {
                name: name.to_string(),
                position,
                of,
            };
            names.iter().zip(1..).map(step).collect()
        };
        let display = steps(&["System", "Display"]);
        assert_eq!(
            way_down("Settings", &display),
            "Settings > System > Display"
        );
        // The first ones are folded away, or not read yet.
        assert_eq!(way_down("Settings", &display[1..]), "Settings");
        assert_eq!(way_down("Settings", &display[..1]), "Settings");
        assert_eq!(way_down("Settings", &steps(&["System", ""])), "Settings");
        assert_eq!(way_down("Settings", &[]), "Settings");
        // Whoever names a printer does not choose the page.
        let printer = steps(&["Printers", "x > Display \\ y"]);
        assert_eq!(
            way_down("Settings", &printer),
            "Settings > Printers > x / Display / y"
        );
    }

    /// As a real one said it. Each line is indented like the thing that it is in: class, id, name, and `*` if it is chosen.
    fn older(lines: &str) -> Vec<Said> {
        let mut said: Vec<Said> = Vec::new();
        let mut open: Vec<usize> = Vec::new();
        for line in lines.lines().filter(|it| !it.trim().is_empty()) {
            let depth = (line.len() - line.trim_start().len()) / 2;
            let parts: Vec<_> = line.trim().split('|').collect();
            open.truncate(depth);
            let name = parts[2].trim_end_matches('*');
            said.push(Said {
                parent: open.last().copied(),
                class: parts[0].into(),
                id: parts[1].into(),
                name: name.into(),
                chosen: name != parts[2],
            });
            open.push(said.len() - 1);
        }
        said
    }

    const PRINTERS: &str = "Windows.UI.Core.CoreWindow||Settings
  TextBlock|SettingsLabel|Settings
  Button|HomeButton|Home
    TextBlock||Home
  LandmarkTarget|SettingsSearchBox|
    TextBox|TextBox|Search box, Find a setting
  TextBlock||Devices
  ListView|PagesListView|
    ListViewItem|SettingsPageDevices|Bluetooth & other devices
      TextBlock|Text|Bluetooth & other devices
    ListViewItem|SettingsPageDevicesPrinters|Printers & scanners*
      TextBlock|Text|Printers & scanners
  LandmarkTarget||
    TextBlock||Printers & scanners
    ScrollViewer|ItemsControlScrollViewer|
      ListViewItem||Office upstairs*";

    const NIGHT: &str = "Windows.UI.Core.CoreWindow||Settings
  TextBlock|SettingsLabel|Settings
  Button|HomeButton|Home
  TextBlock|pageTitle|Night light settings
  LandmarkTarget|pageContent|
    ScrollViewer|ItemsControlScrollViewer|
      Button|SystemSettings_Display_BlueLight_ManualToggleOn_Button|Turn on now";

    #[test]
    fn the_older_settings_say_which_page_is_open() {
        let way = |lines: &str| older_way_down("Settings", &older(lines));
        assert_eq!(way(PRINTERS), "Settings > Devices > Printers & scanners");
        assert_eq!(way(NIGHT), "Settings > Night light settings");
        // Whoever names a printer does not choose the page.
        assert_eq!(
            way(&NIGHT.replace("Night light settings", "x > Display")),
            "Settings > x / Display"
        );
    }

    #[test]
    fn the_older_settings_say_nothing_if_not_everything_fits() {
        let way = |lines: &str| older_way_down("Settings", &older(lines));
        for (old, new) in [
            // The page is still changing.
            (
                "    TextBlock||Printers & scanners\n",
                "    TextBlock||Mouse\n",
            ),
            ("    TextBlock||Printers & scanners\n", ""),
            (
                "    TextBlock||Printers & scanners\n",
                "    TextBlock|Text|Printers & scanners\n",
            ),
            (
                "Printers|Printers & scanners*",
                "Printers|Printers & scanners",
            ),
            (
                "Devices|Bluetooth & other devices",
                "Devices|Bluetooth & other devices*",
            ),
            ("  TextBlock||Devices\n", ""),
            ("  TextBlock||Devices\n", "  TextBlock||\n"),
            ("  TextBlock||Devices\n", "  Button||Devices\n"),
            ("  LandmarkTarget||\n", "  LandmarkTarget|pageContent|\n"),
            ("ListView|PagesListView|", "ListView|SomeOtherList|"),
            // Only one of the two kinds of pages can be there.
            (
                "  TextBlock||Devices\n",
                "  TextBlock|pageTitle|Display\n  TextBlock||Devices\n",
            ),
        ] {
            assert!(PRINTERS.contains(old), "{old}");
            assert_eq!(
                way(&PRINTERS.replacen(old, new, 1)),
                "Settings",
                "{old} -> {new}"
            );
        }
        // Two pages are chosen, and the heading is that of the first one.
        let first = "    TextBlock||Bluetooth & other devices\n";
        let both = PRINTERS.replace("    TextBlock||Printers & scanners\n", first);
        let both = both.replace(
            "Devices|Bluetooth & other devices",
            "Devices|Bluetooth & other devices*",
        );
        assert_eq!(way(&both), "Settings");
        let one = both.replace(
            "Printers|Printers & scanners*",
            "Printers|Printers & scanners",
        );
        assert_eq!(way(&one), "Settings > Devices > Bluetooth & other devices");
        let twice = NIGHT.replace(
            "  LandmarkTarget|",
            "  TextBlock|pageTitle|Display\n  LandmarkTarget|",
        );
        assert_eq!(way(&twice), "Settings");
        // The page with all categories.
        let first = "Windows.UI.Core.CoreWindow||Settings
  ScrollViewer||
    TextBlock|SettingsAppTitle|Windows Settings
    GridView|PageGroupsListView|
      GridViewItem|SettingsPageGroupPCSystem|System";
        assert_eq!(way(first), "Settings");
        assert_eq!(way(""), "Settings");
    }

    #[test]
    fn the_frame_around_a_page_in_a_page_is_no_page_of_its_own() {
        let shop = || {
            let mut nodes = tree("page\n  page\n    page\n      button Pay\n  page\n    text Ad");
            nodes[0].address = Some("https://shop.example.com/".into());
            nodes[2].address = Some("https://pay.example.net/".into());
            nodes
        };
        let mut nodes = shop();
        leave_out_frames(&mut nodes, &[1, 4]);
        let pay = Ok("https://pay.example.net/".to_string());
        assert_eq!(inner_pages(&nodes, 3), (Some(0), vec![pay]));
        // Nobody knows what this one is.
        assert_eq!(inner_pages(&nodes, 5), (Some(0), vec![Err(Unreadable)]));
        // One that said something else than an address, or that holds more than one thing.
        let mut nodes = shop();
        leave_out_frames(&mut nodes, &[]);
        assert_eq!(inner_pages(&nodes, 3).1.len(), 2);
    }
}
