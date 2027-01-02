//! A library in memory, for everybody who tests something around the studio. It writes down what it was asked for.

use crate::studio::{Back, Card, Counts, Deletion, Finished, Left, Pictures, SaveAs, Told};
use openctrl_core::album::{Id, Kind, Search, Time};
use openctrl_core::screen::{Place, Role, Signal};
use openctrl_core::taking::{Display, Seen, Shown, Taken};
use openctrl_picture::{Letters, Neighbor, Pixmap, Sheet, Thing, Whole};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// Small and gray, with one button "Save" in it.
pub fn taken() -> Taken {
    let place = |x, y, width, height| Place {
        x,
        y,
        width,
        height,
    };
    Taken {
        width: 200,
        height: 100,
        rgba: [200, 210, 220, 255].repeat(200 * 100),
        scale: 1.0,
        place: place(0.0, 0.0, 200.0, 100.0),
        seen: vec![Seen {
            name: "Save".into(),
            role: Role::Button,
            place: place(20.0, 20.0, 60.0, 20.0),
            begins_line: None,
        }],
        app: "Browser".into(),
        title: "Our cabin".into(),
        time: [2027, 1, 1, 10, 42, 7],
        incomplete: None,
        unread: None,
        secrets: Vec::new(),
    }
}

/// The same as it lies in the library.
pub fn sheet() -> Sheet {
    Sheet::of(&taken()).unwrap()
}

/// Loading the fonts takes a moment, so all tests share them.
pub fn letters() -> Letters {
    static LETTERS: OnceLock<Letters> = OnceLock::new();
    LETTERS.get_or_init(Letters::new).clone()
}

pub const FORGOTTEN: &str = "The original is gone for good. The picture stays as it looks now.";

pub struct FakePictures {
    /// The newest first. A test can put its own in here.
    pub cards: Mutex<Vec<Card>>,
    /// How each was left.
    pub sheets: Mutex<Vec<(Id, Sheet)>>,
    /// How those were taken that came with [`Pictures::keep`].
    pub originals: Mutex<Vec<(Id, Sheet)>>,
    /// What can be brought back. The number is the place in here.
    deleted: Mutex<Vec<Vec<Card>>>,
    /// Such as "keep" and "copy 200 x 100", in the order in which it was asked.
    pub did: Mutex<Vec<String>>,
    /// Whatever can go wrong goes wrong, and this is why.
    pub fails: Mutex<Option<String>>,
    /// The file of this one is gone, and nothing else of it is left.
    pub lost: Mutex<Option<Id>>,
    /// What the editor has not kept yet.
    pub behind: Mutex<Vec<Id>>,
    /// It can be read, but nothing more can be kept.
    pub is_full: AtomicBool,
    /// There is a mistake in openctrl.
    pub has_a_fault: AtomicBool,
    pub shown: Mutex<Shown>,
    pub styles: Mutex<String>,
    pub own: Mutex<Vec<String>>,
    /// This computer does not know the language, and says this.
    pub cannot_read: Mutex<Option<String>>,
    /// What the system reads in a picture that comes beside another one.
    pub reads: Mutex<Vec<Thing>>,
    /// What is written in them.
    pub written: Mutex<Vec<(Id, String)>>,
    /// How they look. Without one, a card is empty.
    pub small: Mutex<Vec<(Id, Arc<Pixmap>)>>,
    /// These have no small picture.
    pub without_small: Mutex<Vec<Id>>,
    /// Those whose file is not there any more.
    pub gone: Mutex<Vec<Id>>,
}

impl Default for FakePictures {
    /// One display, and nothing in the library.
    fn default() -> FakePictures {
        let shown = Shown {
            displays: vec![Display {
                place: Place {
                    x: 0.0,
                    y: 0.0,
                    width: 1440.0,
                    height: 900.0,
                },
                scale: 2.0,
            }],
            windows: Vec::new(),
            around: Vec::new(),
        };
        FakePictures {
            cards: Mutex::default(),
            sheets: Mutex::default(),
            originals: Mutex::default(),
            deleted: Mutex::default(),
            did: Mutex::default(),
            fails: Mutex::default(),
            lost: Mutex::default(),
            behind: Mutex::default(),
            is_full: AtomicBool::default(),
            has_a_fault: AtomicBool::default(),
            shown: Mutex::new(shown),
            styles: Mutex::default(),
            own: Mutex::default(),
            cannot_read: Mutex::default(),
            reads: Mutex::default(),
            written: Mutex::default(),
            small: Mutex::default(),
            without_small: Mutex::default(),
            gone: Mutex::default(),
        }
    }
}

impl FakePictures {
    /// What it was asked for since this was called last.
    pub fn did(&self) -> Vec<String> {
        std::mem::take(&mut *self.did.lock().unwrap())
    }

    /// As the real one does after many of them.
    pub fn forgets_deletions(&self) {
        let mut deleted = self.deleted.lock().unwrap();
        deleted.iter_mut().for_each(Vec::clear);
    }

    fn does(&self, what: impl Into<String>) -> Result<(), String> {
        assert!(!self.has_a_fault.load(Ordering::Relaxed), "as it was told");
        self.did.lock().unwrap().push(what.into());
        self.fails.lock().unwrap().clone().map_or(Ok(()), Err)
    }

    fn sheet(&self, id: &Id) -> Result<Sheet, String> {
        let sheets = self.sheets.lock().unwrap();
        let found = sheets.iter().find(|(it, _)| it == id);
        found
            .map(|(_, sheet)| sheet.clone())
            .ok_or_else(|| "This picture is not in your pictures any more.".into())
    }

    fn change(&self, ids: &[Id], change: impl Fn(&mut Card)) {
        let mut cards = self.cards.lock().unwrap();
        cards
            .iter_mut()
            .filter(|card| ids.contains(&card.id))
            .for_each(change);
    }
}

fn size(picture: &Finished) -> String {
    format!("{} x {}", picture.picture.width(), picture.picture.height())
}

impl Pictures for FakePictures {
    fn shown(&self) -> Result<Shown, String> {
        self.does("shown")?;
        Ok(self.shown.lock().unwrap().clone())
    }

    fn now(&self) -> Time {
        [2027, 1, 1, 11, 0, 0]
    }

    fn keep(&self, taken: &Taken) -> Result<Id, String> {
        self.does("keep")?;
        let mut cards = self.cards.lock().unwrap();
        let id = Id::read(&format!("20270101-104207-{}", cards.len() + 1)).unwrap();
        cards.insert(
            0,
            Card {
                id: id.clone(),
                kind: Kind::Picture,
                name: taken.title.clone(),
                app: taken.app.clone(),
                taken: taken.time,
                own_words: Vec::new(),
                seconds: 0.0,
                is_saved: false,
                has_marks: true,
            },
        );
        let sheet = Sheet::of(taken).unwrap();
        for kept in [&self.sheets, &self.originals] {
            kept.lock().unwrap().push((id.clone(), sheet.clone()));
        }
        Ok(id)
    }

    fn open(&self, id: &Id) -> Result<Sheet, String> {
        self.does(format!("open {id}"))?;
        self.sheet(id)
    }

    fn original(&self, id: &Id) -> Result<Option<Sheet>, String> {
        self.does(format!("original {id}"))?;
        let originals = self.originals.lock().unwrap();
        let original = originals.iter().find(|(it, _)| it == id);
        Ok(original.map(|(_, sheet)| sheet.clone()))
    }

    fn forget_original(&self, ids: &[Id]) -> Told {
        self.does(format!("forget {} originals", ids.len()))?;
        for id in ids {
            let own = |name: &str| self.own_picture(name);
            let flat = Left::drawn(self.sheet(id)?, &letters(), own);
            let flat = Sheet {
                ground: flat.finished.picture,
                marks: Vec::new(),
                whole: Whole::default(),
                ..flat.sheet
            };
            for kept in [&self.sheets, &self.originals] {
                let mut kept = kept.lock().unwrap();
                kept.retain(|(it, _)| it != id);
                kept.push((id.clone(), flat.clone()));
            }
        }
        Ok(FORGOTTEN.into())
    }

    fn open_file(&self, _: &Path) -> Result<Sheet, String> {
        self.does("open a file")?;
        Ok(Sheet::of(&taken()).unwrap())
    }

    fn neighbor(&self, picture: &Finished) -> Neighbor {
        let can_read = self.cannot_read.lock().unwrap().is_none();
        let things = can_read.then(|| self.reads.lock().unwrap().clone().into());
        Neighbor {
            picture: picture.picture.clone(),
            scale: picture.scale,
            things,
        }
    }

    fn neighbor_from_file(&self, file: &Path) -> Result<Neighbor, String> {
        let sheet = self.open_file(file)?;
        Ok(Neighbor {
            picture: sheet.ground,
            scale: sheet.scale,
            things: Some(sheet.things),
        })
    }

    fn leave(&self, id: &Id, left: &Left) -> Result<(), String> {
        self.does(format!("leave {id} with {} marks", left.sheet.marks.len()))?;
        if self.is_full.load(Ordering::Relaxed) {
            return Err("The disk is full. Make some room.".into());
        }
        let mut sheets = self.sheets.lock().unwrap();
        sheets.retain(|(it, _)| it != id);
        sheets.push((id.clone(), left.sheet.clone()));
        Ok(())
    }

    fn letters(&self) -> Letters {
        let _ = self.does("letters");
        letters()
    }

    fn keep_draft(&self, number: u64, _: &Finished) -> Result<(), String> {
        self.does(format!("draft {number}"))
    }

    fn let_draft_go(&self, number: u64) {
        let _ = self.does(format!("no draft {number}"));
    }

    fn save_drafts(&self) -> Option<Told> {
        None
    }

    fn own_styles(&self) -> Result<String, String> {
        Ok(self.styles.lock().unwrap().clone())
    }

    fn keep_saved(&self, _: &Path, _: Time) -> Result<Id, String> {
        unreachable!("no window takes screenshots")
    }

    fn keep_own_styles(&self, text: &str) -> Result<Option<String>, String> {
        self.does("keep own styles")?;
        *self.styles.lock().unwrap() = text.into();
        Ok(None)
    }

    fn own_pictures(&self) -> Vec<String> {
        self.own.lock().unwrap().clone()
    }

    fn own_picture(&self, name: &str) -> Option<Arc<Pixmap>> {
        let is_there = self.own.lock().unwrap().iter().any(|it| it == name);
        is_there.then(|| Arc::new(Pixmap::new(10, 10).unwrap()))
    }

    fn add_own_picture(&self, file: &Path) -> Result<String, String> {
        self.does("add own picture")?;
        let name = file.file_stem().unwrap().to_string_lossy().into_owned();
        self.own.lock().unwrap().push(name.clone());
        Ok(name)
    }

    fn copy(&self, picture: &Finished) -> Told {
        self.does(format!("copy {}", size(picture)))?;
        Ok("Copied".into())
    }

    fn copy_words(&self, words: &str) -> Told {
        self.does(format!("copy words {words}"))?;
        Ok("Copied".into())
    }

    fn save(&self, id: Option<&Id>, picture: &Finished, how: &SaveAs) -> Told {
        self.does(format!("save {} {how:?}", size(picture)))?;
        self.change(id.map_or(&[], std::slice::from_ref), |card| {
            card.is_saved = true;
        });
        Ok("Saved as “Our cabin” in Screenshots".into())
    }

    fn print(&self, picture: &Finished, signal: &Signal) -> Told {
        signal
            .check()
            .map_err(|_| "It was stopped before it reached the printer.")?;
        self.does(format!("print {}", size(picture)))?;
        Ok("Sent to the printer".into())
    }

    /// By its kind, its day, and the words in its name, its app, its own words and the picture.
    fn search(&self, search: &Search) -> Result<Vec<Card>, String> {
        self.does("search")?;
        let cards = self.cards.lock().unwrap();
        let span = search.when.map(|when| when.span(self.now()));
        let fits = |card: &&Card| {
            let is_then = span.is_none_or(|(from, to)| from <= card.taken && card.taken < to);
            if !is_then || search.kind.is_some_and(|kind| kind != card.kind) {
                return false;
            }
            let written = self.written.lock().unwrap();
            let written = written.iter().find(|(id, _)| *id == card.id);
            let written = written.map_or("", |(_, text)| text);
            let names = format!("{} {} {:?}", card.name, card.app, card.own_words);
            let text = format!("{names} {written}").to_lowercase();
            let mut words = search
                .words
                .iter()
                .chain(&search.app)
                .chain(&search.own_word);
            words.all(|word| text.contains(&word.to_lowercase()))
        };
        let most = search.most.unwrap_or(usize::MAX);
        Ok(cards.iter().filter(fits).take(most).cloned().collect())
    }

    fn counts(&self) -> Result<Counts, String> {
        self.does("counts")?;
        let cards = self.cards.lock().unwrap();
        let of = |kind| cards.iter().filter(|card| card.kind == kind).count();
        let several = |names: Vec<&String>| {
            let mut counts: Vec<(String, usize)> = Vec::new();
            for name in names {
                match counts.iter_mut().find(|(it, _)| it == name) {
                    Some((_, count)) => *count += 1,
                    None => counts.push((name.clone(), 1)),
                }
            }
            counts.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
            counts
        };
        Ok(Counts {
            pictures: of(Kind::Picture),
            videos: of(Kind::Video),
            moving: of(Kind::Moving),
            apps: several(cards.iter().map(|card| &card.app).collect()),
            own_words: several(cards.iter().flat_map(|card| &card.own_words).collect()),
        })
    }

    fn cannot_read(&self) -> Option<String> {
        self.cannot_read.lock().unwrap().clone()
    }

    fn small(&self, id: &Id) -> Option<Arc<Pixmap>> {
        self.does(format!("small {id}")).ok()?;
        if self.without_small.lock().unwrap().contains(id) {
            return None;
        }
        let small = self.small.lock().unwrap();
        let small = small.iter().find(|(it, _)| it == id);
        let empty = || Arc::new(Pixmap::new(200, 100).unwrap());
        Some(small.map_or_else(empty, |(_, small)| small.clone()))
    }

    fn is_gone(&self, id: &Id) -> bool {
        self.gone.lock().unwrap().contains(id)
    }

    fn words(&self, id: &Id) -> Result<String, String> {
        self.does(format!("words {id}"))?;
        Ok(self.sheet(id)?.words())
    }

    fn finished(&self, id: &Id) -> Result<Finished, String> {
        self.does(format!("finished {id}"))?;
        if self.lost.lock().unwrap().as_ref() == Some(id) {
            return Err("The file of this picture is not where it was saved.".into());
        }
        let own = |name: &str| self.own_picture(name);
        Ok(Left::drawn(self.open(id)?, &letters(), own).finished)
    }

    fn are_behind(&self, ids: Vec<Id>) {
        *self.behind.lock().unwrap() = ids;
    }

    fn as_left(&self, _: &Id) -> Result<Finished, String> {
        unreachable!("only the engine asks for it")
    }

    fn add_words(&self, ids: &[Id], words: &[String]) -> Told {
        self.does(format!("add {words:?}"))?;
        self.change(ids, |card| card.own_words.extend_from_slice(words));
        Ok("Done".into())
    }

    fn take_words_off(&self, ids: &[Id], words: &[String]) -> Told {
        self.does(format!("take off {words:?}"))?;
        self.change(ids, |card| card.own_words.retain(|it| !words.contains(it)));
        Ok("Done".into())
    }

    fn delete(&self, ids: &[Id]) -> Result<Deletion, String> {
        self.does(format!("delete {}", ids.len()))?;
        let mut cards = self.cards.lock().unwrap();
        let (gone, left) = cards.drain(..).partition(|card| ids.contains(&card.id));
        *cards = left;
        let mut deleted = self.deleted.lock().unwrap();
        deleted.push(gone);
        Ok(Deletion {
            number: deleted.len() as u64 - 1,
            told: "Deleted".into(),
        })
    }

    fn bring_back(&self, number: u64) -> Back {
        if let Err(why) = self.does("bring back") {
            return Back {
                told: Err(why),
                is_left: true,
            };
        }
        let mut deleted = self.deleted.lock().unwrap();
        let back = deleted.get_mut(number as usize).map(std::mem::take);
        let back = back.unwrap_or_default();
        let told = match back.is_empty() {
            true => Err("It was deleted too long ago.".into()),
            false => Ok("It is back".into()),
        };
        let mut cards = self.cards.lock().unwrap();
        cards.extend(back);
        cards.sort_by(|one, other| (other.taken, &other.id).cmp(&(one.taken, &one.id)));
        Back {
            told,
            is_left: false,
        }
    }

    fn show_in_folder(&self, id: &Id) -> Told {
        self.does(format!("show {id}"))?;
        Ok(String::new())
    }

    fn rests(&self) {
        let _ = self.does("rests");
    }

    fn ends(&self) {
        let _ = self.does("ends");
    }
}
