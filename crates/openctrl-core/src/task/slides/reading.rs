//! What the AI gets to see of a presentation that is there already.

use super::super::offscreen::{Tried, did};
use super::super::page;
use super::super::run::Run;
use super::{name_of, slides};
use crate::privacy::Masker;
use crate::slides::{Kept, Presentation, Presenter, Slide};
use serde_json::Value;
use std::hash::{DefaultHasher, Hash, Hasher};

impl Run<'_, '_> {
    pub(super) fn reads(&mut self, presenter: &dyn Presenter, kept: &Kept) -> Tried {
        let told = self.what_stands_in(presenter, kept)?;
        let changed = if kept.is_untouched { "" } else { SOMEBODY_ELSE };
        did(format!("done. {told}{changed}"))
    }

    /// Instead of a change whose numbers may mean other slides by now.
    pub(super) fn shows_the_new_ones(&mut self, presenter: &dyn Presenter, kept: &Kept) -> Tried {
        let told = self.what_stands_in(presenter, kept)?;
        Err(format!("{CHANGED_SINCE} {told}"))
    }

    /// From now on the AI knows it like this.
    fn what_stands_in(&mut self, presenter: &dyn Presenter, kept: &Kept) -> Result<String, String> {
        let is_own = self.memory.shelf.at(&kept.file).is_some();
        if !is_own {
            // Whoever may change it before reading it may do so afterwards, whatever else the task reads until then.
            if self.may_change(presenter, kept) {
                self.memory.shelf.means(&kept.file);
            }
            // An AI wrote it, and it may have got its words from a page.
            self.memory.told.has_read_none_of_others(None);
        }
        let masker = &mut self.memory.masker;
        masker.knows(&kept.presentation.private);
        let name = page::quote(name_of(&kept.file), page::NAME, masker);
        let presentation = &kept.presentation;
        // What is private is often clear only from what stands beside it. Once it is known, it is hidden everywhere.
        masker.mask(&texts(presentation));
        let all: Result<Vec<_>, _> = (1..)
            .zip(&presentation.slides)
            .map(|(number, slide)| Ok(format!("{number} {}", for_the_ai(slide, masker)?)))
            .collect();
        let all = all
            .map_err(|_: serde_json::Error| CANNOT_BE_READ)?
            .join("\n");
        let (part, rest) = self.first_part(&all, true).unwrap_or((all, String::new()));
        let mut hash = DefaultHasher::new();
        (&name, &part).hash(&mut hash);
        self.memory.learned |= self.memory.read.insert(hash.finish());
        self.memory.shelf.sees(&kept.file, presentation);
        let told = format!(
            "This is {name}, with {} and the look \"{}\":\n{}\n{rest}",
            slides(presentation.slides.len()),
            presentation.look.word(),
            page::lines(&part, usize::MAX)
        );
        Ok(told.trim_end().to_owned())
    }
}

/// Every text in it, line by line, with the cells of a table beside each other.
pub(super) fn texts(presentation: &Presentation) -> String {
    let of_one = |slide: &Slide| {
        let rows = slide.table.iter().map(|row| row.join("\t"));
        let mut others = Slide {
            table: Vec::new(),
            ..slide.clone()
        };
        let others: Vec<_> = others.texts().into_iter().map(|it| it.clone()).collect();
        others
            .into_iter()
            .chain(rows)
            .collect::<Vec<_>>()
            .join("\n")
    };
    let all: Vec<_> = presentation.slides.iter().map(of_one).collect();
    all.join("\n")
}

/// In the words in which it writes one itself.
fn for_the_ai(slide: &Slide, masker: &mut Masker) -> Result<String, serde_json::Error> {
    let mut slide = Slide {
        // Only who writes the file needs it.
        taken: None,
        ..slide.clone()
    };
    for text in slide.texts() {
        *text = masker.mask(text).as_str().to_owned();
    }
    let mut slide = serde_json::to_value(slide)?;
    if let Some(picture) = slide.get_mut("picture") {
        *picture = Value::from("is there");
    }
    serde_json::to_string(&slide)
}

const CANNOT_BE_READ: &str = "This presentation cannot be read.";
const CHANGED_SINCE: &str = "Nothing was changed, because somebody else has changed this presentation since you last saw it, and its slides have \
    other numbers or other words now. Send what is still to be changed once more, with the numbers that stand here.";
const SOMEBODY_ELSE: &str = "\nSomebody has worked on the file since, and that does not stand here. Look at it in its app if it matters.";
