//! What the library can do with the one that is open in the editor or in the window for cutting, said there.

use super::Act;
use crate::studio::{Pictures, Studio};
use gpui::Context;
use openctrl_core::album::{self, Does, Id, NOT_THERE, Search, Which};
use openctrl_core::spoken::plain_words;

/// "Add the word tax to it" and "take the word tax off it". Without "it", they are words to write, or to take out of the picture.
pub fn notes_a_word(text: &str) -> Option<Act> {
    const IT: [&str; 9] = [
        "it",
        "this",
        "that",
        "picture",
        "image",
        "screenshot",
        "photo",
        "video",
        "recording",
    ];
    let words = plain_words(text);
    let names = |all: &[&str], word: Option<&String>| word.is_some_and(|it| all.contains(&&**it));
    let is_named = words
        .iter()
        .take(3)
        .any(|it| names(&["word", "words", "tag", "tags"], Some(it)));
    if !is_named || !names(&IT, words.last()) {
        return None;
    }
    match album::read(text)?.does {
        Does::Add(own, Which::It) => Some(Act::Add(own)),
        Does::TakeOff(own, Which::It) => Some(Act::TakeOff(own)),
        _ => None,
    }
}

/// What the library does with it, and the window knows nothing of. Nothing if others are meant.
pub fn can_do(does: Does) -> Option<Act> {
    let is_open_one = |which: &Which| match which {
        Which::It => true,
        Which::Found(search) => {
            let without_kind = Search {
                kind: None,
                ..search.clone()
            };
            without_kind.is_everything()
        }
        Which::Numbers(_) | Which::Shown => false,
    };
    match does {
        Does::Delete(which) if is_open_one(&which) => Some(Act::Delete),
        Does::ShowFile(which) if is_open_one(&which) => Some(Act::ShowFile),
        Does::Add(own, which) if is_open_one(&which) => Some(Act::Add(own)),
        Does::TakeOff(own, which) if is_open_one(&which) => Some(Act::TakeOff(own)),
        _ => None,
    }
}

impl Studio {
    /// As if somebody had chosen it there. Whoever has it open keeps it first.
    pub(in crate::studio) fn library_does_with(
        &mut self,
        act: Act,
        id: Id,
        cx: &mut Context<Self>,
    ) {
        let all = |pictures: &dyn Pictures| pictures.search(&Search::default());
        let all = self.ask(all, cx);
        cx.spawn(async move |this, cx| {
            let all = all.await.unwrap_or_default();
            let card = all.into_iter().find(|it| it.id == id);
            let _ = this.update(cx, |this, cx| match card {
                Some(card) => this.library_does(act, vec![card], cx),
                None => this.says(NOT_THERE, cx),
            });
        })
        .detach();
    }
}
