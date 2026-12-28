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
    use super::super::tree::tests::tree;
    use super::*;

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
}
