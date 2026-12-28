//! What a control belongs to: the dialog, the form, the message. The safety rules read all of it.

use super::kind::Part;
use super::tree::{Node, above, is_usable, takes_text, told_by};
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
    if let Some(root) = std::iter::once(index)
        .chain(above(nodes, index))
        .find(is_named)
    {
        return Some(Around {
            root,
            certain: true,
        });
    }
    let scope = page(nodes, index).unwrap_or(0);
    let mut fields = (scope..nodes[scope].end).filter(|&it| is_filled_in(nodes, it, scope));
    let root = fields.find_map(|field| {
        if nodes[field].role == Role::TextArea {
            return Some(scope);
        }
        let has_button = |it: &usize| {
            let inside = &nodes[*it..nodes[*it].end];
            inside.iter().any(|it| it.role == Role::Button)
        };
        let form = above(nodes, field).find(has_button)?;
        let holds_it = form >= scope && (form..nodes[form].end).contains(&index);
        holds_it.then_some(form)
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
    let mut words: Vec<String> = Vec::new();
    let mut add = |text: &str| {
        let text = text.trim();
        if !text.is_empty() {
            words.push(text.into());
        }
    };
    for (index, node) in nodes.iter().enumerate().take(nodes[root].end).skip(root) {
        // The text inside a button is its name, which stands there already.
        if !told_by(nodes, index).any(|it| it >= root) {
            add(&node.name);
        }
        if takes_text(node.role) && node.role != Role::PasswordField {
            add(node.value.as_deref().unwrap_or_default());
        }
    }
    words
}

/// The button that Return presses if this control has the focus. `default` is the one that the window names for that.
pub fn pressed_by_return(nodes: &[Node], index: usize, default: Option<usize>) -> Option<usize> {
    let role = nodes[index].role;
    if role == Role::TextArea {
        return None;
    }
    // Windows presses the button that has the focus, whatever else the dialog names.
    if matches!(role, Role::Button | Role::Link) {
        return Some(index);
    }
    if page(nodes, index).is_none() {
        return default;
    }
    if !takes_text(role) {
        return None;
    }
    let form = around(nodes, index)?.root;
    let mut buttons = (form..nodes[form].end).filter(|&it| nodes[it].role == Role::Button);
    let only = buttons.next();
    only.filter(|_| buttons.next().is_none())
}

/// The button that Space presses if this control has the focus.
pub fn pressed_by_space(nodes: &[Node], index: usize) -> Option<usize> {
    let role = nodes[index].role;
    (is_usable(role) && !takes_text(role)).then_some(index)
}

/// The language that a page says it is in, if its texts do not say otherwise. Only the part before the first dash.
pub fn language<'a>(said: &str, texts: impl Iterator<Item = &'a str>) -> Option<String> {
    let said = said.split(['-', '_']).next().unwrap_or_default();
    let said = said.trim().to_lowercase();
    let (mut latin, mut others) = (0, 0);
    for letter in texts.flat_map(str::chars).filter(|it| it.is_alphabetic()) {
        match letter.is_ascii() {
            true => latin += 1,
            false => others += 1,
        }
    }
    // Only English is judged by its words, so only a wrong "English" could do harm.
    let is_wrong = said == "en" && others * 5 > latin + others;
    (!said.is_empty() && !is_wrong).then_some(said)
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
    use super::super::tree::tests::{at, tree};
    use super::*;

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
        let all = [
            "alert",
            "Delete 3 files?",
            "This cannot be undone.",
            "Cancel",
            "OK",
        ];
        assert_eq!(words_around(window, "OK"), all);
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
  area Message=See you there
  text budget.pdf";
        let all = [
            "Send",
            "To",
            "Sam, Alex",
            "Subject",
            "Friday",
            "Message",
            "See you there",
            "budget.pdf",
        ];
        assert_eq!(words_around(window, "Send"), all);
    }

    #[test]
    fn a_password_is_never_among_the_words() {
        let nodes = tree("dialog\n  secret Password=open sesame\n  button Sign in");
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
        let pay = around(&nodes, at(&nodes, "Pay")).unwrap();
        assert!(pay.root == 1 && pay.certain);
        assert_eq!(around(&nodes, at(&nodes, "Other")), None);
    }

    #[test]
    fn return_presses_the_button_with_the_focus_or_else_the_one_of_the_dialog() {
        let nodes = tree("dialog\n  field Name\n  area Notes\n  button Cancel\n  button Save");
        let save = Some(at(&nodes, "Save"));
        let cancel = at(&nodes, "Cancel");
        assert_eq!(pressed_by_return(&nodes, at(&nodes, "Name"), save), save);
        assert_eq!(pressed_by_return(&nodes, cancel, save), Some(cancel));
        // Not from a text with several lines, where it starts a new one.
        assert_eq!(pressed_by_return(&nodes, at(&nodes, "Notes"), save), None);
    }

    #[test]
    fn return_on_a_page_presses_what_has_the_focus_or_sends_the_form() {
        let nodes = tree("page\n  link Terms\n  form\n    field Card number\n    button Pay now");
        let pay = Some(at(&nodes, "Pay now"));
        let terms = at(&nodes, "Terms");
        assert_eq!(pressed_by_return(&nodes, terms, None), Some(terms));
        let card = at(&nodes, "Card number");
        assert_eq!(pressed_by_return(&nodes, card, None), pay);
        // With two buttons nobody can say which one it is.
        let nodes = tree("page\n  form\n    field Card\n    button Pay\n    button Back");
        assert_eq!(pressed_by_return(&nodes, at(&nodes, "Card"), None), None);
    }

    #[test]
    fn space_presses_a_button_and_writes_in_a_field() {
        let nodes = tree("group\n  button Pay\n  field Name");
        assert_eq!(pressed_by_space(&nodes, 1), Some(1));
        assert_eq!(pressed_by_space(&nodes, 2), None);
        assert_eq!(pressed_by_space(&nodes, 0), None);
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
    fn a_language_counts_only_if_the_texts_agree() {
        let english = ["Delete 3 files?", "Cancel"];
        assert_eq!(language("en-GB", english.into_iter()), Some("en".into()));
        assert_eq!(language("de", ["Löschen"].into_iter()), Some("de".into()));
        assert_eq!(language("en", ["Удалить", "Отмена"].into_iter()), None);
        assert_eq!(language("", english.into_iter()), None);
        assert_eq!(language("en", std::iter::empty()), Some("en".into()));
    }
}
