//! What Windows and its apps do in a way of their own.

use super::around::language;
use super::kind::{Part, is_window_button};
use super::tree::{Node, is_usable};
use openctrl_core::screen::Role;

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

/// Such as `Settings > System > Display`. Only `Settings` if one of the headings is missing, as in a narrow window, because then
/// nobody knows which page it is.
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
    use super::super::page::inner_pages;
    use super::super::tree::tests::tree;
    use super::*;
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
