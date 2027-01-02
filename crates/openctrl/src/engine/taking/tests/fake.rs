//! A library and a clipboard in memory. Both write down what they were asked for.

use openctrl_core::album::{Id, Search, Time};
use openctrl_core::insert::Loan;
use openctrl_core::screen::Signal;
use openctrl_core::taking::{Shown, Taken};
use openctrl_picture::{Letters, Neighbor, Pixmap, Sheet};
use openctrl_ui::{Back, Card, Counts, Deletion, Finished, Left, Pictures, SaveAs, Told};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct Library {
    /// Such as "keep Our cabin" and "copy 2 x 1".
    pub did: Mutex<Vec<String>>,
    /// Whatever begins with this word goes wrong, and this is why.
    pub fails: Mutex<Option<(&'static str, &'static str)>>,
    /// What is on the screen. Nothing if nobody can say that.
    pub shown: Mutex<Option<Shown>>,
}

impl Library {
    fn does(&self, what: String, then: &str) -> Told {
        let fails = *self.fails.lock().unwrap();
        let why = fails.filter(|(word, _)| what.starts_with(word));
        self.did.lock().unwrap().push(what);
        why.map_or_else(|| Ok(then.into()), |(_, why)| Err(why.into()))
    }
}

pub fn id() -> Id {
    Id::read("2027-01-01-104207").unwrap()
}

fn size(picture: &Finished) -> String {
    format!("{} x {}", picture.picture.width(), picture.picture.height())
}

/// The rest is for the windows.
impl Pictures for Library {
    fn keep(&self, taken: &Taken) -> Result<Id, String> {
        self.does(format!("keep {}", taken.title), "")?;
        Ok(id())
    }

    fn copy(&self, picture: &Finished) -> Told {
        self.does(format!("copy {}", size(picture)), "Copied")
    }

    fn copy_words(&self, words: &str) -> Told {
        self.does(format!("copy the words {words}"), "The words are copied")
    }

    fn save(&self, id: Option<&Id>, picture: &Finished, how: &SaveAs) -> Told {
        let id = id.map_or("nothing".into(), Id::to_string);
        let what = format!("save {id}, {}, {:?}", size(picture), how.format);
        self.does(what, "Saved as “Our cabin” in Screenshots")
    }

    fn delete(&self, ids: &[Id]) -> Result<Deletion, String> {
        let ids: Vec<_> = ids.iter().map(Id::to_string).collect();
        let told = self.does(format!("delete {}", ids.join(", ")), "Deleted")?;
        Ok(Deletion { number: 1, told })
    }

    fn letters(&self) -> Letters {
        panic!("the fonts take a second and much memory, and nothing here needs them")
    }

    fn keep_draft(&self, _: u64, _: &Finished) -> Result<(), String> {
        unreachable!()
    }

    fn let_draft_go(&self, _: u64) {
        unreachable!()
    }

    fn save_drafts(&self) -> Option<Told> {
        unreachable!()
    }

    fn shown(&self) -> Result<Shown, String> {
        let shown = self.shown.lock().unwrap().clone();
        shown.ok_or_else(|| "Nobody can look.".into())
    }

    fn now(&self) -> Time {
        unreachable!()
    }

    fn keep_saved(&self, _: &Path, _: Time) -> Result<Id, String> {
        unreachable!()
    }

    fn open(&self, _: &Id) -> Result<Sheet, String> {
        unreachable!()
    }

    fn original(&self, _: &Id) -> Result<Option<Sheet>, String> {
        unreachable!()
    }

    fn forget_original(&self, _: &[Id]) -> Told {
        unreachable!()
    }

    fn open_file(&self, _: &Path) -> Result<Sheet, String> {
        unreachable!()
    }

    fn neighbor(&self, _: &Finished) -> Neighbor {
        unreachable!()
    }

    fn neighbor_from_file(&self, _: &Path) -> Result<Neighbor, String> {
        unreachable!()
    }

    fn leave(&self, _: &Id, _: &Left) -> Result<(), String> {
        unreachable!()
    }

    fn own_styles(&self) -> Result<String, String> {
        unreachable!()
    }

    fn keep_own_styles(&self, _: &str) -> Result<Option<String>, String> {
        unreachable!()
    }

    fn own_pictures(&self) -> Vec<String> {
        unreachable!()
    }

    fn own_picture(&self, _: &str) -> Option<Arc<Pixmap>> {
        unreachable!()
    }

    fn add_own_picture(&self, _: &Path) -> Result<String, String> {
        unreachable!()
    }

    fn print(&self, _: &Finished, _: &Signal) -> Told {
        unreachable!()
    }

    fn search(&self, _: &Search) -> Result<Vec<Card>, String> {
        unreachable!()
    }

    fn counts(&self) -> Result<Counts, String> {
        unreachable!()
    }

    fn cannot_read(&self) -> Option<String> {
        unreachable!()
    }

    fn small(&self, _: &Id) -> Option<Arc<Pixmap>> {
        unreachable!()
    }

    fn is_gone(&self, _: &Id) -> bool {
        unreachable!()
    }

    fn words(&self, _: &Id) -> Result<String, String> {
        unreachable!()
    }

    fn finished(&self, _: &Id) -> Result<Finished, String> {
        unreachable!()
    }

    fn are_behind(&self, _: Vec<Id>) {
        unreachable!()
    }

    fn as_left(&self, _: &Id) -> Result<Finished, String> {
        unreachable!()
    }

    fn add_words(&self, _: &[Id], _: &[String]) -> Told {
        unreachable!()
    }

    fn take_words_off(&self, _: &[Id], _: &[String]) -> Told {
        unreachable!()
    }

    fn bring_back(&self, number: u64) -> Back {
        Back {
            told: self.does(format!("bring back {number}"), "It is back"),
            is_left: false,
        }
    }

    fn show_in_folder(&self, _: &Id) -> Told {
        unreachable!()
    }

    fn rests(&self) {
        unreachable!()
    }

    fn ends(&self) {
        unreachable!()
    }
}

#[derive(Default)]
pub struct Board {
    /// How often a picture was lent to it, and how often that was over.
    pub lent: AtomicUsize,
    pub given_back: AtomicUsize,
    /// The last picture that was lent.
    pub png: Mutex<Vec<u8>>,
    /// The last file that was lent.
    pub file: Mutex<Option<PathBuf>>,
    /// It lies there now. The person copies something else if a test takes it away.
    pub has_picture: AtomicBool,
    /// So often it was pasted.
    pub pasted: AtomicUsize,
    /// So often it was something else.
    pub pasted_else: AtomicUsize,
    /// Nothing can be lent, and this is why.
    pub stays: Mutex<Option<&'static str>>,
}

impl Board {
    pub fn lend(self: &Arc<Self>, png: &[u8]) -> Result<Box<dyn Loan>, String> {
        assert!(png.starts_with(b"\x89PNG"), "only a PNG can be pasted");
        *self.png.lock().unwrap() = png.into();
        self.lies_there()
    }

    pub fn lend_file(self: &Arc<Self>, file: &Path) -> Result<Box<dyn Loan>, String> {
        *self.file.lock().unwrap() = Some(file.into());
        self.lies_there()
    }

    fn lies_there(self: &Arc<Self>) -> Result<Box<dyn Loan>, String> {
        if let Some(why) = *self.stays.lock().unwrap() {
            return Err(why.into());
        }
        self.lent.fetch_add(1, Ordering::SeqCst);
        self.has_picture.store(true, Ordering::SeqCst);
        Ok(Box::new(Lent(self.clone())))
    }

    /// Whether it was the picture. Otherwise it was what the person had copied.
    pub fn paste(&self) -> bool {
        let has_picture = self.has_picture.load(Ordering::SeqCst);
        let count = if has_picture {
            &self.pasted
        } else {
            &self.pasted_else
        };
        count.fetch_add(1, Ordering::SeqCst);
        has_picture
    }

    /// Lent, pasted and given back.
    pub fn counts(&self) -> [usize; 3] {
        [&self.lent, &self.pasted, &self.given_back].map(|it| it.load(Ordering::SeqCst))
    }
}

struct Lent(Arc<Board>);

impl Loan for Lent {
    fn is_there(&self) -> bool {
        self.0.has_picture.load(Ordering::SeqCst)
    }

    fn give_back(self: Box<Self>) {
        self.0.has_picture.store(false, Ordering::SeqCst);
        self.0.given_back.fetch_add(1, Ordering::SeqCst);
    }

    fn give_back_later(self: Box<Self>) {
        self.give_back();
    }
}
