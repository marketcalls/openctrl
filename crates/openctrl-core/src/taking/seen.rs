//! What is in a picture, with its name and its place: the controls of the window, or the words that are recognized in it.

use super::shot::{Shot, shared};
use super::{Seen, Taken};
use crate::safety::holds_a_secret;
use crate::screen::{Control, Desktop, Look, Picture, Place, Role, Trouble, Word, visible};
use png::{BitDepth, ColorType, Compression, Encoder};

/// An app with fewer names than this does not tell what is in its window. Only its frame has names then.
const FEWEST_NAMES: usize = 4;
/// At most so many rows of pixels are recognized at once. The systems make a higher picture smaller, and then small letters are lost.
const BAND: u32 = 2000;
/// So many of them are in both, in points, or a line would be cut in two.
const SHARED: f32 = 60.0;

/// Whether the app tells what is in its window.
pub(super) fn tells_names(look: &Look) -> bool {
    let named = look.controls.iter().filter(|it| is_named(it));
    named.take(FEWEST_NAMES).count() == FEWEST_NAMES
}

fn is_named(control: &Control) -> bool {
    !control.frame && !control.name.trim().is_empty()
}

/// The controls of the window in front that the picture shows, cut to it. What is in a field is there as a text of its own, but
/// never of a field for something secret.
pub(super) fn controls_in(look: &Look, shot: &Shot) -> Vec<Seen> {
    let window = look.window.as_ref().map(|it| it.place);
    let menu = look.menu.iter().map(|it| &it.control);
    let mut all: Vec<Seen> = Vec::new();
    for control in look.controls.iter().chain(menu) {
        // What is scrolled out of sight still has a place.
        let place = match window {
            Some(window) if !control.in_menu && look.controls.contains(control) => {
                shared(window, control.place)
            }
            _ => Some(control.place),
        };
        let Some(place) = place.and_then(|it| shot.shows(it)) else {
            continue;
        };
        for seen in named(control, place) {
            if !all.contains(&seen) {
                all.push(seen);
            }
        }
    }
    all
}

/// A control by its name, and what is in it.
pub(super) fn named(control: &Control, place: Place) -> Vec<Seen> {
    let seen = |role, name: String| Seen {
        name,
        role,
        place,
        begins_line: None,
    };
    let mut all = Vec::new();
    let name = visible(&control.name);
    if is_named(control) {
        all.push(seen(control.role, name.clone()));
    } else if control.role == Role::PasswordField {
        all.push(seen(control.role, "Password".into()));
    }
    let is_field = matches!(control.role, Role::TextField | Role::TextArea);
    let value = control.value.as_deref().map(visible).unwrap_or_default();
    let is_new = !value.is_empty() && value != name;
    if is_field && is_new && !is_secret(control) {
        all.push(seen(Role::Text, value));
    }
    all
}

/// One of several that the person chooses from, where it is on the screen.
pub(super) fn with_its_place(control: &Control) -> Seen {
    Seen {
        name: visible(&control.name),
        role: control.role,
        place: control.place,
        begins_line: None,
    }
}

pub(super) fn is_secret(control: &Control) -> bool {
    let hint = control.hint.as_deref().unwrap_or_default();
    holds_a_secret(control.role, &control.name) || holds_a_secret(control.role, hint)
}

/// The places in which nothing may be read, in the points of the picture.
pub(super) fn secrets_in(look: &Look, shot: &Shot) -> Vec<Place> {
    let secret = look.controls.iter().filter(|it| is_secret(it));
    secret.filter_map(|it| shot.shows(it.place)).collect()
}

/// Finds the words in a picture that comes from a file, and puts them into it. An error if nobody can read pictures here, and then
/// it is still a good picture. `reads` is what the system recognizes in a part of it.
pub fn recognize(taken: &mut Taken, reads: Reads) -> Result<(), Trouble> {
    let lines = words_in(taken, reads).inspect_err(|trouble| {
        taken.unread = Some(match trouble {
            Trouble::Failed(why) => why.clone(),
            _ => "The system did not answer in time.".into(),
        });
    })?;
    taken.seen.extend(from_words(lines));
    Ok(())
}

/// The words in a picture, line by line.
pub type Reads<'a> = &'a mut dyn FnMut(&Picture) -> Result<Vec<Vec<Word>>, Trouble>;

/// The words in the picture, line by line, without those in a field for something secret. An error if nobody can read pictures
/// here.
fn words_in(taken: &Taken, reads: Reads) -> Result<Vec<Vec<Word>>, Trouble> {
    let shared_rows = ((SHARED * taken.scale) as u32).clamp(1, BAND / 4);
    let mut lines: Vec<Vec<Word>> = Vec::new();
    let mut top = 0;
    loop {
        let bottom = (top + BAND).min(taken.height);
        let band = band(taken, top, bottom)
            .ok_or_else(|| Trouble::Failed("This picture cannot be read.".into()))?;
        let found = reads(&band)?;
        let is_known = |line: &Vec<Word>| lines.iter().rev().take(80).any(|it| is_same(it, line));
        let new: Vec<_> = found.into_iter().filter(|it| !is_known(it)).collect();
        // A line at the edge of the band can be cut. The next band has all of it.
        let edge = bottom.saturating_sub(shared_rows / 2);
        let edge = taken.place.y + edge as f32 / taken.scale;
        let is_last = bottom == taken.height;
        lines.extend(new.into_iter().filter(|it| is_last || end_of(it) < edge));
        if is_last {
            break;
        }
        top = bottom - shared_rows;
    }
    for line in &mut lines {
        let is_covered = |word: &Word| taken.secrets.iter().any(|it| has_middle(*it, word.place));
        line.retain(|word| !word.text.trim().is_empty() && !is_covered(word));
    }
    lines.retain(|line| !line.is_empty());
    Ok(lines)
}

fn end_of(line: &[Word]) -> f32 {
    let ends = line.iter().map(|it| it.place.y + it.place.height);
    ends.fold(f32::MIN, f32::max)
}

fn has_middle(place: Place, of: Place) -> bool {
    place.has(of.x + of.width / 2.0, of.y + of.height / 2.0)
}

/// Whether both are the same line, found in two bands.
fn is_same(one: &[Word], other: &[Word]) -> bool {
    let text = |line: &[Word]| line.iter().map(|it| it.text.len()).sum::<usize>();
    let (Some(a), Some(b)) = (one.first(), other.first()) else {
        return false;
    };
    has_middle(a.place, b.place) && (text(one) == text(other) || a.text == b.text)
}

/// These rows as a file, as a desktop wants it.
fn band(taken: &Taken, top: u32, bottom: u32) -> Option<Picture> {
    let line = taken.width as usize * 4;
    let rows = taken
        .rgba
        .get(top as usize * line..bottom as usize * line)?;
    let mut png = Vec::new();
    let mut encoder = Encoder::new(&mut png, taken.width, bottom - top);
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    encoder.set_compression(Compression::Fast);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(rows).ok()?;
    writer.finish().ok()?;
    Some(Picture {
        png: png.into(),
        place: Place {
            y: taken.place.y + top as f32 / taken.scale,
            height: (bottom - top) as f32 / taken.scale,
            ..taken.place
        },
    })
}

/// As things in the picture, each word by itself.
fn from_words(lines: Vec<Vec<Word>>) -> Vec<Seen> {
    let words = lines.into_iter().flat_map(|line| {
        line.into_iter().enumerate().map(|(index, word)| Seen {
            name: word.text,
            role: Role::Text,
            place: word.place,
            begins_line: Some(index == 0),
        })
    });
    words.collect()
}

/// All the text that can be seen in a picture, line by line, recognized on this computer. Nothing of a field for something secret.
pub fn text_of(taken: &Taken, desktop: &mut dyn Desktop) -> Result<String, Trouble> {
    let lines = words_in(taken, &mut |it| desktop.words(it))?;
    let text = |line: &Vec<Word>| {
        let words: Vec<_> = line.iter().map(|it| it.text.as_str()).collect();
        words.join(" ")
    };
    let lines: Vec<_> = lines.iter().map(text).collect();
    match lines.is_empty() {
        true => Err(Trouble::Failed("I found no text there.".into())),
        false => Ok(lines.join("\n")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from_a_file(width: u32, height: u32) -> Taken {
        let (scale, all) = (2.0, width as usize * height as usize * 4);
        Taken {
            width,
            height,
            rgba: vec![255; all],
            scale,
            place: Place {
                x: 0.0,
                y: 0.0,
                width: width as f32 / scale,
                height: height as f32 / scale,
            },
            seen: Vec::new(),
            app: String::new(),
            title: "Our cabin".into(),
            time: [2027, 1, 1, 10, 42, 7],
            incomplete: None,
            unread: None,
            secrets: Vec::new(),
        }
    }

    #[test]
    fn the_words_of_a_file_get_into_it() {
        let mut taken = from_a_file(40, 20);
        let word = |text: &str, x| Word {
            text: text.into(),
            place: Place {
                x,
                y: 2.0,
                width: 5.0,
                height: 4.0,
            },
        };
        let line = vec![word("The", 1.0), word("lake", 8.0)];
        let mut asked = 0;
        let mut reads = |part: &Picture| {
            asked += 1;
            assert_eq!((part.place.width, part.place.height), (20.0, 10.0));
            Ok(vec![line.clone()])
        };
        assert_eq!(recognize(&mut taken, &mut reads), Ok(()));
        let words: Vec<_> = taken
            .seen
            .iter()
            .map(|it| (&it.name[..], it.begins_line))
            .collect();
        assert_eq!(words, [("The", Some(true)), ("lake", Some(false))]);
        assert_eq!(asked, 1);
        assert_eq!(taken.area_of(&taken.seen[1]).x, 16.0);
    }

    #[test]
    fn a_computer_that_cannot_read_leaves_the_picture_as_it_is() {
        let mut taken = from_a_file(40, 5_000);
        let why = Trouble::Failed("No languages here.".into());
        let done = recognize(&mut taken, &mut |_| Err(why.clone()));
        assert_eq!((done, taken.seen.len()), (Err(why), 0));
        assert_eq!(taken.unread.as_deref(), Some("No languages here."));
    }
}
