//! What the library is asked to show: the choice at the side, and what somebody looks for in addition.

use openctrl_core::album::{Kind, Search, typed};

/// The choice at the side.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    All,
    Kind(Kind),
    App(String),
    OwnWord(String),
}

impl Side {
    pub fn search(&self) -> Search {
        let mut search = Search::default();
        match self {
            Side::All => {}
            Side::Kind(kind) => search.kind = Some(*kind),
            Side::App(app) => search.app = Some(app.clone()),
            Side::OwnWord(own) => search.own_word = Some(own.clone()),
        }
        search
    }

    /// What is left to look for, if this choice is a part of it.
    fn rest_of(&self, search: &Search) -> Option<Search> {
        let (own, mut rest) = (self.search(), search.clone());
        let is_part = match self {
            Side::All => true,
            Side::Kind(_) => rest.kind.take() == own.kind,
            Side::App(_) => rest.app.take() == own.app,
            Side::OwnWord(_) => rest.own_word.take() == own.own_word,
        };
        is_part.then_some(rest)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wanted {
    pub side: Side,
    /// What stands in the field. Nothing if it leaves nothing out.
    pub field: Search,
    /// They want to see nothing else: "only those from yesterday". Otherwise the others stand below.
    pub only: bool,
}

impl Wanted {
    /// As somebody says it, whatever was there before.
    pub fn of(search: &Search) -> Wanted {
        let mut wanted = Wanted::default();
        wanted.take(search);
        wanted
    }

    /// Fewer of those that are there.
    pub fn narrowed(&self, by: &Search) -> Wanted {
        let now = self.found().unwrap_or_else(|| self.side.search());
        let mut wanted = Wanted {
            side: self.side.clone(),
            ..Wanted::default()
        };
        wanted.take(&now.narrowed(by));
        wanted.only = !wanted.field.is_everything();
        wanted
    }

    /// The choice at the side stays if it still says a part of it. "My videos" alone are a choice at the side.
    fn take(&mut self, search: &Search) {
        let kind = search.kind.map(Side::Kind).unwrap_or_default();
        if kind.search() == *search {
            (self.side, self.field) = (kind, Search::default());
            return;
        }
        self.field = self.side.rest_of(search).unwrap_or_else(|| {
            self.side = Side::All;
            search.clone()
        });
    }

    /// The field was changed by hand.
    pub fn typed(&mut self, text: &str) {
        self.field = typed(text);
        self.only = false;
    }

    /// What to look for besides the choice at the side. Nothing if the field is empty.
    pub fn found(&self) -> Option<Search> {
        (!self.field.is_everything()).then(|| self.side.search().narrowed(&self.field))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::album::{Does, read};

    fn said(text: &str) -> Search {
        match read(text).unwrap_or_else(|| panic!("{text}")).does {
            Does::Show(search) | Does::Narrow(search) => search,
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn what_is_at_the_side_is_chosen_there() {
        let pictures = Wanted::of(&said("show my pictures"));
        assert_eq!(pictures.side, Side::Kind(Kind::Picture));
        assert_eq!(pictures.found(), None);
        assert_eq!(Wanted::of(&said("show everything")), Wanted::default());
        let invoice = Wanted::of(&said("show my pictures with the invoice"));
        assert_eq!(invoice.side, Side::All, "the others stand below");
        assert_eq!(invoice.field.in_words(), "pictures with invoice");
        assert!(!invoice.only);
    }

    #[test]
    fn only_some_of_them_are_fewer_than_before() {
        let videos = Wanted::default().narrowed(&said("only videos"));
        assert_eq!(videos.side, Side::Kind(Kind::Video));
        assert!(!videos.only, "nothing stands below anyway");
        let yesterday = videos.narrowed(&said("only those from yesterday"));
        assert_eq!(yesterday.side, Side::Kind(Kind::Video));
        assert_eq!(yesterday.field.in_words(), "from yesterday");
        assert!(yesterday.only);
        let found = yesterday.found().unwrap();
        assert_eq!(found.in_words(), "videos from yesterday");
        // They want pictures instead now, and still those from yesterday.
        let pictures = yesterday.narrowed(&said("only pictures"));
        assert_eq!(pictures.side, Side::All);
        let found = pictures.found().unwrap();
        assert_eq!(found.in_words(), "pictures from yesterday");
    }

    #[test]
    fn what_is_typed_is_looked_for_in_the_choice_at_the_side() {
        let mut wanted = Wanted {
            side: Side::App("Mail".into()),
            ..Wanted::default()
        };
        wanted.typed("invoice");
        let found = wanted.found().unwrap();
        assert_eq!(found.in_words(), "from Mail with invoice");
        wanted.only = true;
        wanted.typed("  ");
        assert_eq!((wanted.found(), wanted.only), (None, false));
        let tax = Side::OwnWord("tax".into());
        assert_eq!(tax.search().in_words(), "tagged tax");
    }
}
