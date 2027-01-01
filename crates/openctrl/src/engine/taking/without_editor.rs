//! What happens with a picture that nobody wants to change first: it is saved or copied at once, or only its words are. The library
//! has the picture then, too.

use super::{Done, Taking, finished};
use crate::ending::{self, Problem, problem};
use openctrl_core::album::Id;
use openctrl_core::screen::Desktop;
use openctrl_core::taking::{self, Taken};
use openctrl_ui::{Pictures, SaveAs, Told};

pub(super) fn save(
    taken: &Taken,
    taking: &Taking,
    pictures: &dyn Pictures,
) -> Result<(Done, Option<Id>), Problem> {
    let how = SaveAs {
        name: None,
        format: taking.saved_as.map(Into::into),
    };
    let picture = finished(taken)?;
    let kept = pictures.keep(taken);
    let saved = pictures.save(kept.as_ref().ok(), &picture, &how);
    let done = with_the_library(saved, &kept, "I could not save the picture", taken)?;
    Ok((done, kept.ok()))
}

pub(super) fn copy(taken: &Taken, pictures: &dyn Pictures) -> Result<Done, Problem> {
    let picture = finished(taken)?;
    let kept = pictures.keep(taken);
    let copied = pictures.copy(&picture);
    with_the_library(copied, &kept, "I could not copy the picture", taken)
}

/// Both of it can go wrong by itself, and neither stops the other.
fn with_the_library(
    told: Told,
    kept: &Result<Id, String>,
    title: &str,
    taken: &Taken,
) -> Result<Done, Problem> {
    let text = told.map_err(|why| {
        let there = kept.is_ok().then_some("The picture is in your pictures.");
        let text = [Some(why.as_str()), there].into_iter().flatten();
        problem(title, &text.collect::<Vec<_>>().join("\n"), None)
    })?;
    let mut done = Done::new(text, taken);
    if let Err(why) = kept {
        done.more.push(format!("It is not in your pictures. {why}"));
    }
    Ok(done)
}

/// Without what stands in a field for a password. Whoever wants the words did not ask for a picture, so
/// the library gets none.
pub(super) fn copy_words(
    taken: &Taken,
    desktop: &mut dyn Desktop,
    pictures: &dyn Pictures,
) -> Result<Done, Problem> {
    let not_copied = |why: String| problem("I could not copy the words", &why, None);
    let words = taking::text_of(taken, desktop);
    let words = words.map_err(|trouble| not_copied(ending::in_words(trouble)))?;
    let told = pictures.copy_words(&words).map_err(not_copied)?;
    Ok(Done::new(told, taken))
}
