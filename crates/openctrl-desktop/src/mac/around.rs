//! What a control belongs to: the dialog, the form, the message. The safety rules read all of it.

use super::kind::Part;
use super::tree::{Node, above, takes_text, told_by};
use openctrl_core::screen::Role;

/// The dialog, form or message around a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Around {
    pub root: usize,
    /// The app itself says that this is a dialog or a form. Otherwise it only looks like one.
    pub certain: bool,
}

/// Nothing if the control stands for itself, such as a button in the toolbar of a player.
pub fn around(nodes: &[Node], index: usize) -> Option<Around> {
    let is_named = |it: &usize| matches!(nodes[*it].part, Part::Dialog | Part::Form);
    let mut from_here = std::iter::once(index).chain(above(nodes, index));
    if let Some(root) = from_here.find(is_named) {
        return Some(Around {
            root,
            certain: true,
        });
    }
    let scope = page(nodes, index).unwrap_or(0);
    let mut fields = (scope..nodes[scope].end).filter(|&it| is_filled_in(nodes, it, scope));
    let first = fields.next()?;
    let mut fields = std::iter::once(first).chain(fields);
    let root = fields.find_map(|field| {
        if nodes[field].role == Role::TextArea {
            return Some(scope);
        }
        let has_button = |it: &usize| {
            nodes[*it..nodes[*it].end]
                .iter()
                .any(|it| it.role == Role::Button)
        };
        let form = above(nodes, field).find(has_button)?;
        (form >= scope && (form..nodes[form].end).contains(&index)).then_some(form)
    })?;
    Some(Around {
        root,
        certain: false,
    })
}

/// The page it is on, if it is on one.
fn page(nodes: &[Node], index: usize) -> Option<usize> {
    above(nodes, index).find(|&it| nodes[it].part == Part::Page)
}

/// Whether a person fills this in for the window or page `scope`. Not the address field of a browser, and not a search.
fn is_filled_in(nodes: &[Node], index: usize, scope: usize) -> bool {
    let node = &nodes[index];
    let mut between = above(nodes, index).take_while(|&it| it != scope);
    takes_text(node.role)
        && node.part != Part::Search
        && !between.any(|it| matches!(nodes[it].part, Part::Toolbar | Part::Page))
}

/// All texts, names and contents in it, but nothing of a password field except its name.
pub fn words(nodes: &[Node], root: usize) -> Vec<String> {
    // The text inside a button is its name, which stands there already.
    let is_told = |index| told_by(nodes, index).any(|it| it >= root);
    let mut words: Vec<String> = Vec::new();
    let inside = nodes.iter().enumerate().take(nodes[root].end).skip(root);
    for (index, node) in inside {
        let content = takes_text(node.role) && node.role != Role::PasswordField;
        let value = node.value.as_deref().filter(|_| content);
        let name = (!is_told(index)).then_some(node.name.as_str());
        let said = name.into_iter().chain(value).map(str::trim);
        words.extend(said.filter(|it| !it.is_empty()).map(String::from));
    }
    words
}

/// The button that Return presses if this control has the focus. `default` is the one that the window names for that.
pub fn pressed_by_return(nodes: &[Node], index: usize, default: Option<usize>) -> Option<usize> {
    let role = nodes[index].role;
    let itself = matches!(role, Role::Button | Role::Link).then_some(index);
    if role == Role::TextArea {
        return None;
    }
    if page(nodes, index).is_none() {
        return default.or(itself);
    }
    if itself.is_some() || !takes_text(role) {
        return itself;
    }
    let form = around(nodes, index)?.root;
    let mut buttons = (form..nodes[form].end).filter(|&it| nodes[it].role == Role::Button);
    let only = buttons.next();
    only.filter(|_| buttons.next().is_none())
}

/// The language that an app or a page says it is in, if its texts do not say otherwise. Only the part before the first dash.
pub fn language<'a>(said: &str, texts: impl Iterator<Item = &'a str>) -> Option<String> {
    let said = said.split(['-', '_']).next().unwrap_or_default();
    let said = said.trim().to_lowercase();
    let letters = texts.flat_map(str::chars).filter(|c| c.is_alphabetic());
    let (latin, others): (Vec<char>, _) = letters.partition(char::is_ascii);
    // Only English is judged by its words, so only a wrong "English" could do harm.
    let is_wrong = said == "en" && others.len() * 5 > latin.len() + others.len();
    (!said.is_empty() && !is_wrong).then_some(said)
}

/// Whether these names in the menu bar are English ones. One alone proves nothing: other languages say "File" or "Help" too.
pub fn is_english(menus: &[String]) -> bool {
    let has = |name: &str| menus.iter().any(|it| it == name);
    let sure = ["View", "Window", "Format", "Go"];
    let common = ["File", "Edit", "Help"];
    sure.iter().any(|it| has(it)) && common.iter().any(|it| has(it))
}

#[cfg(test)]
mod tests {
    use super::super::tree::tests::tree;
    use super::*;

    fn at(nodes: &[Node], name: &str) -> usize {
        nodes.iter().position(|node| node.name == name).unwrap()
    }

    fn words_around(drawing: &str, name: &str) -> Vec<String> {
        let nodes = tree(drawing);
        around(&nodes, at(&nodes, name)).map_or(Vec::new(), |it| words(&nodes, it.root))
    }

    #[test]
    fn a_dialog_tells_everything_that_is_in_it() {
        let window = "
group
  text Budget.pdf
  dialog alert
    text Delete 3 files?
    text This cannot be undone.
    group
      button Cancel
      button OK
        text OK";
        assert_eq!(
            words_around(window, "OK"),
            [
                "alert",
                "Delete 3 files?",
                "This cannot be undone.",
                "Cancel",
                "OK"
            ]
        );
        assert_eq!(words_around(window, "Budget.pdf"), Vec::<String>::new());
    }

    #[test]
    fn a_dialog_in_a_row_keeps_its_words() {
        let nodes = tree("list\n  row\n    dialog\n      text Delete Alice?\n      button OK");
        assert_eq!(words(&nodes, 2), ["Delete Alice?", "OK"]);
    }

    #[test]
    fn a_message_window_tells_who_gets_it_and_what_is_in_it() {
        let window = "
group
  bar
    button Send
  field To=Sam, Alex
  field Subject=Friday
  area Message=See you\\nthere
  text budget.pdf";
        assert_eq!(
            words_around(window, "Send"),
            [
                "Send",
                "To",
                "Sam, Alex",
                "Subject",
                "Friday",
                "Message",
                "See you\\nthere",
                "budget.pdf"
            ]
        );
    }

    #[test]
    fn a_password_is_never_among_the_words() {
        let mut nodes = tree("dialog\n  secret Password\n  button Sign in");
        nodes[1].value = Some("open sesame".into());
        assert_eq!(words(&nodes, 0), ["Password", "Sign in"]);
    }

    #[test]
    fn a_plain_form_is_the_smallest_group_with_a_field_and_a_button() {
        let window = "
page
  group
    link Home
  group
    field Your name=Sam
    button Join";
        assert_eq!(words_around(window, "Join"), ["Your name", "Sam", "Join"]);
        assert_eq!(words_around(window, "Home"), Vec::<String>::new());
    }

    #[test]
    fn the_search_field_and_the_address_field_make_no_form() {
        let window = "
group
  bar
    field Address=example.com
    button Reload
  search Search
  button Play";
        assert_eq!(words_around(window, "Play"), Vec::<String>::new());
        assert_eq!(words_around(window, "Reload"), Vec::<String>::new());
    }

    #[test]
    fn a_form_on_a_page_does_not_reach_the_buttons_of_the_browser() {
        let window = "
group
  bar
    button Reload
  page
    area Comment=Nice
    button Post";
        assert_eq!(words_around(window, "Reload"), Vec::<String>::new());
        assert_eq!(words_around(window, "Post"), ["Comment", "Nice", "Post"]);
    }

    #[test]
    fn a_form_that_the_page_names_is_certain() {
        let nodes = tree("page\n  form\n    button Pay\n  button Other");
        let pay = around(&nodes, at(&nodes, "Pay"));
        assert_eq!(
            pay,
            Some(Around {
                root: 1,
                certain: true
            })
        );
        assert_eq!(around(&nodes, at(&nodes, "Other")), None);
    }

    #[test]
    fn return_presses_the_default_button_but_not_from_a_text_with_several_lines() {
        let nodes = tree("dialog\n  field Name\n  area Notes\n  button Cancel\n  button Save");
        let save = Some(at(&nodes, "Save"));
        assert_eq!(pressed_by_return(&nodes, at(&nodes, "Name"), save), save);
        assert_eq!(pressed_by_return(&nodes, at(&nodes, "Notes"), save), None);
        // In a window the default button wins, also over the one with the focus.
        assert_eq!(pressed_by_return(&nodes, at(&nodes, "Cancel"), save), save);
    }

    #[test]
    fn return_on_a_page_presses_what_has_the_focus_or_sends_the_form() {
        let nodes = tree("page\n  link Terms\n  form\n    field Card number\n    button Pay now");
        let pay = Some(at(&nodes, "Pay now"));
        let terms = at(&nodes, "Terms");
        assert_eq!(pressed_by_return(&nodes, terms, None), Some(terms));
        assert_eq!(
            pressed_by_return(&nodes, at(&nodes, "Card number"), None),
            pay
        );
        // With two buttons nobody can say which one it is.
        let nodes = tree("page\n  form\n    field Card\n    button Pay\n    button Back");
        assert_eq!(pressed_by_return(&nodes, at(&nodes, "Card"), None), None);
    }

    #[test]
    fn the_menu_bar_shows_whether_an_app_is_in_english() {
        let english = |names: &str| {
            let names: Vec<_> = names.split(' ').map(String::from).collect();
            is_english(&names)
        };
        assert!(english("Notes File Edit Format View Window Help"));
        assert!(!english(
            "Notizen Ablage Bearbeiten Darstellung Fenster Hilfe"
        ));
        assert!(!english("Notes File Edit Lihat Jendela Bantuan"));
        assert!(!english("Notities Archief Wijzig Weergave Venster Help"));
        assert!(!english(""));
    }

    #[test]
    fn a_language_counts_only_if_the_texts_agree() {
        let english = ["Delete 3 files?", "Cancel"];
        assert_eq!(language("en-GB", english.into_iter()), Some("en".into()));
        assert_eq!(language("de", ["Löschen"].into_iter()), Some("de".into()));
        assert_eq!(language("en", ["Удалить", "Отмена"].into_iter()), None);
        assert_eq!(language("", english.into_iter()), None);
        assert_eq!(language("en", std::iter::empty()), Some("en".into()));
    }
}
