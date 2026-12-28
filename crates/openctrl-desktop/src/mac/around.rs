//! What a control belongs to: the dialog, the form, the message. The safety rules read all of it.

use super::kind::{self, Part};
use super::tree::{Node, above, takes_text, told_by};
use openctrl_core::screen::{Field, Role};

/// The dialog, form or message around a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Around {
    pub root: usize,
    /// The app itself says that this is a dialog or a form. Otherwise it only looks like one.
    pub certain: bool,
}

/// Nothing if the control stands for itself, such as a button in the toolbar of a player.
pub fn around(nodes: &[Node], index: usize) -> Option<Around> {
    let nearest = |part| {
        let mut from_here = std::iter::once(index).chain(above(nodes, index));
        from_here.find(|&it| nodes[it].part == part)
    };
    // The question of a dialog often stands outside of the form with its buttons.
    if let Some(root) = nearest(Part::Dialog).or_else(|| nearest(Part::Form)) {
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

/// One text in the surroundings, and what it belongs to. The numbers are positions in the list of nodes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub text: String,
    /// The list and the row in it, the outermost ones.
    pub row: Option<(usize, usize)>,
    pub field: Option<usize>,
    /// Only something to read, and nothing to use.
    pub plain: bool,
}

/// All texts, names and contents in it, but nothing of a password field except its name.
pub fn said(nodes: &[Node], root: usize) -> Vec<Said> {
    // The text inside a button is its name, which stands there already.
    let is_told = |index| told_by(nodes, index).any(|it| it >= root);
    let mut all = Vec::new();
    for index in root..nodes[root].end {
        let node = &nodes[index];
        let is_field = takes_text(node.role);
        // The text on such a button is its value, and a text of a kind that openctrl does not know may be anything.
        let shows_value = is_field || matches!(node.role, Role::PopUpButton | Role::Other);
        let value = node
            .value
            .as_deref()
            .filter(|it| shows_value && *it != node.name);
        let value = value.filter(|_| !is_secret(node));
        let name = (!is_told(index)).then_some(node.name.as_str());
        let texts = name.into_iter().chain(value).map(str::trim);
        all.extend(texts.filter(|it| !it.is_empty()).map(|text| Said {
            text: text.into(),
            row: row(nodes, index, root),
            field: is_field.then_some(index),
            plain: matches!(
                node.role,
                Role::Text | Role::Heading | Role::Image | Role::Row | Role::Cell
            ),
        }));
    }
    all
}

pub fn words(nodes: &[Node], root: usize) -> Vec<String> {
    said(nodes, root).into_iter().map(|it| it.text).collect()
}

fn row(nodes: &[Node], index: usize, root: usize) -> Option<(usize, usize)> {
    let from_here = std::iter::once(index).chain(above(nodes, index));
    let rows = from_here.take_while(|&it| it > root);
    let row = rows.filter(|&it| nodes[it].part == Part::Row).last()?;
    Some((nodes[row].parent?, row))
}

fn is_secret(node: &Node) -> bool {
    let named =
        takes_text(node.role) && (kind::is_secret(&node.name) || kind::is_secret(&node.hint));
    node.role == Role::PasswordField || named
}

/// What can be filled in there, and what is in it. The content of a password field stays empty.
pub fn fields(nodes: &[Node], root: usize) -> Vec<Field> {
    let all = (root..nodes[root].end).filter(|&it| takes_text(nodes[it].role));
    let field = |index: usize| {
        let node = &nodes[index];
        Field {
            name: node.name.trim().into(),
            content: if is_secret(node) {
                String::new()
            } else {
                content(nodes, index)
            },
        }
    };
    all.map(field).collect()
}

/// With the names of what stands in the field beside the text, such as the people who get a message.
fn content(nodes: &[Node], index: usize) -> String {
    let text = nodes[index].value.as_deref().unwrap_or_default();
    let inside = index + 1..nodes[index].end;
    let inside = nodes[inside]
        .iter()
        .filter(|it| matches!(it.role, Role::Button | Role::PopUpButton | Role::Link));
    let mut parts: Vec<&str> = inside.map(|it| it.name.trim()).collect();
    if parts.is_empty() || !kind::stands_for_more(text) {
        return text.into();
    }
    let typed = text.split([kind::STAND_IN, ',', ';']).map(str::trim);
    parts.extend(typed);
    parts.retain(|it| !it.is_empty());
    parts.join(", ")
}

/// Whether the only change is that a chat has gone on: new lines below the others and above the message, and perhaps the oldest
/// ones have left the list. The message itself, whoever gets it and everything else is as it was.
pub fn is_the_same_chat(before: &[Said], now: &[Said]) -> bool {
    let (Some(before), Some(now)) = (Chat::new(before), Chat::new(now)) else {
        return false;
    };
    let last = before.middle.iter().rposition(|it| it.row.is_some());
    let last = last.or_else(|| before.middle.iter().rposition(|it| it.plain));
    let Some(last) = last else { return false };
    if before.middle.iter().any(is_about_who_gets_it) {
        return false;
    }
    let (lines, after) = before.middle.split_at(last + 1);
    let mut rows: Vec<_> = lines.iter().filter_map(|it| it.row).collect();
    let list = rows.last().map(|it| it.0);
    rows.retain(|it| Some(it.0) == list);
    rows.dedup();
    let only_lines_are_new = |gone: &[(usize, usize)]| {
        let is_left = |it: &&Said| it.row.is_none_or(|row| !gone.contains(&row));
        let left: Vec<_> = lines.iter().filter(is_left).collect();
        let Some(new) = now.middle.len().checked_sub(left.len() + after.len()) else {
            return false;
        };
        let (old, rest) = now.middle.split_at(left.len());
        let (new, rest) = rest.split_at(new);
        // Another list could be the one with what is attached.
        let list_now = old.iter().rev().find_map(|it| it.row).map(|it| it.0);
        let is_line = |it: &Said| match list_now {
            None => list.is_none() && it.plain,
            list => it.row.map(|it| it.0) == list,
        };
        texts(old).eq(left.iter().map(|it| it.text.as_str()))
            && is_same(rest, after)
            && new.iter().all(is_line)
    };
    // One old line has to be left, or it is another chat.
    let mut gone = 0..rows.len().max(1);
    is_same(before.top, now.top)
        && is_same(before.message, now.message)
        && gone.any(|gone| only_lines_are_new(&rows[..gone]))
}

/// Then what follows are people, and one more of them is more than a new line.
fn is_about_who_gets_it(said: &Said) -> bool {
    let label = said.text.trim_end_matches([':', ' ']).to_lowercase();
    said.row.is_none() && matches!(label.as_str(), "to" | "cc" | "bcc" | "recipients")
}

fn texts(said: &[Said]) -> impl Iterator<Item = &str> {
    said.iter().map(|it| it.text.as_str())
}

fn is_same(a: &[Said], b: &[Said]) -> bool {
    texts(a).eq(texts(b))
}

/// What stands around a message, from the top down.
struct Chat<'a> {
    /// Up to the last field before the message. In a mail this is where it says who gets it.
    top: &'a [Said],
    /// In a chat, what was said so far.
    middle: &'a [Said],
    /// The field for the message, and everything behind it, such as an attachment.
    message: &'a [Said],
}

impl Chat<'_> {
    fn new(said: &[Said]) -> Option<Chat<'_>> {
        let field = said.iter().rev().find_map(|it| it.field);
        let start = said
            .iter()
            .position(|it| it.field == field && field.is_some())?;
        let (before, message) = said.split_at(start);
        let top = before.iter().rposition(|it| it.field.is_some());
        let (top, middle) = before.split_at(top.map_or(0, |it| it + 1));
        Some(Chat {
            top,
            middle,
            message,
        })
    }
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
    fn a_form_in_a_dialog_does_not_hide_the_question_above_it() {
        let window = "
page
  dialog
    head Delete your account?
    form
      button OK";
        let nodes = tree(window);
        let ok = around(&nodes, at(&nodes, "OK")).unwrap();
        assert!(ok.certain);
        assert_eq!(words(&nodes, ok.root), ["Delete your account?", "OK"]);
    }

    #[test]
    fn a_choice_on_a_button_is_a_text_too() {
        let nodes = tree("dialog\n  popup Share with=Everyone\n  popup =Red\n  button Share");
        assert_eq!(words(&nodes, 0), ["Share with", "Everyone", "Red", "Share"]);
    }

    #[test]
    fn the_fields_say_who_gets_a_message_and_what_is_in_it() {
        let nodes = tree(
            "
group
  field To=\u{fffc}, \u{fffc} al
    button Sam
    button Kim
  field Subject
  area Message=  See you\\nat 5
  secret Password=open sesame
  field CVV=123
  button Send",
        );
        let fields: Vec<_> = fields(&nodes, 0)
            .into_iter()
            .map(|it| (it.name, it.content))
            .collect();
        let field = |name: &str, content: &str| (name.to_string(), content.to_string());
        assert_eq!(
            fields,
            [
                field("To", "Sam, Kim, al"),
                field("Subject", ""),
                field("Message", "  See you\\nat 5"),
                field("Password", ""),
                field("CVV", "")
            ]
        );
        assert!(!words(&nodes, 0).contains(&"123".into()));
    }

    fn goes_on(before: &str, now: &str) -> bool {
        is_the_same_chat(&said(&tree(before), 0), &said(&tree(now), 0))
    }

    /// Who it is with, the lines, and the message with a button before and after it.
    fn chat(with: &str, lines: &[&str], message: &str, attached: &str) -> String {
        let rows: String = lines
            .iter()
            .map(|it| format!("\n    row\n      text {it}"))
            .collect();
        format!(
            "group\n  head {with}\n  list{rows}\n  button Emoji\n  area Message={message}{attached}\n  button Send"
        )
    }

    #[test]
    fn a_chat_may_go_on_while_a_person_thinks_about_a_message() {
        let before = chat("Sam", &["Hi", "Lunch?", "Where?"], "At 5", "");
        let longer = chat("Sam", &["Hi", "Lunch?", "Where?", "Hello?"], "At 5", "");
        assert!(goes_on(&before, &before) && goes_on(&before, &longer));
        // The list shows only so many lines.
        let moved = chat("Sam", &["Where?", "Hello?", "Anyone?"], "At 5", "");
        assert!(goes_on(&before, &moved));
    }

    #[test]
    fn a_chat_that_is_not_the_same_any_more_does_not_count_as_going_on() {
        let lines = ["Hi", "Lunch?", "Where?"];
        let before = chat("Sam", &lines, "At 5", "");
        for (what, now) in [
            ("somebody else", chat("Kim", &lines, "At 5", "")),
            (
                "one more person",
                chat("Sam\n  text Kim", &lines, "At 5", ""),
            ),
            ("another message", chat("Sam", &lines, "At 6", "")),
            (
                "something attached",
                chat("Sam", &lines, "At 5", "\n  text budget.pdf"),
            ),
            ("something attached above", {
                let line = "\n  button Emoji";
                before.replace(line, &format!("\n  text budget.pdf{line}"))
            }),
            ("something attached in a list of its own", {
                let line = "\n  button Emoji";
                before.replace(
                    line,
                    &format!("\n  list\n    row\n      text budget.pdf{line}"),
                )
            }),
            (
                "a line from the middle gone",
                chat("Sam", &["Hi", "Where?"], "At 5", ""),
            ),
            (
                "another line",
                chat("Sam", &["Hi", "Dinner?", "Where?"], "At 5", ""),
            ),
            (
                "no old line left",
                chat("Sam", &["Hello", "again"], "At 5", ""),
            ),
        ] {
            assert!(!goes_on(&before, &now), "{what}");
        }
    }

    #[test]
    fn a_mail_to_one_more_person_is_not_a_chat_that_goes_on() {
        let mail = |people: &str| {
            format!(
                "group\n  list{people}\n  field To\n  field Subject=Hi\n  area Text=At 5\n  button Send"
            )
        };
        let sam = "\n    row\n      text Sam";
        let kim = "\n    row\n      text Kim";
        assert!(!goes_on(&mail(sam), &mail(&format!("{sam}{kim}"))));
        // The same without a field to add them in.
        let mail = |people: &str| format!("group\n  list To{people}\n  area Text=At 5");
        assert!(!goes_on(&mail(sam), &mail(&format!("{sam}{kim}"))));
        let mail = |people: &str| format!("group\n  text To:\n  text {people}\n  area Text=At 5");
        assert!(!goes_on(&mail("Sam"), &mail("Sam\n  text Kim")));
        // The same with nothing but texts.
        let mail = |people: &str| format!("group\n  text {people}\n  field To\n  area Text=At 5");
        assert!(!goes_on(&mail("Sam"), &mail("Sam\n  text Kim")));
    }

    #[test]
    fn a_chat_without_a_list_may_go_on_too() {
        let chat =
            |lines: &str| format!("group\n  head Sam{lines}\n  area Message=At 5\n  button Send");
        let before = chat("\n  text Hi\n  text Lunch?");
        assert!(goes_on(
            &before,
            &chat("\n  text Hi\n  text Lunch?\n  text Where?")
        ));
        assert!(!goes_on(&before, &chat("\n  text Lunch?\n  text Where?")));
        assert!(!goes_on(
            &before,
            &chat("\n  text Kim\n  text Hi\n  text Lunch?")
        ));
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
