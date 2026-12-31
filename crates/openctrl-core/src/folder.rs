//! The folders that every person has, wherever the system keeps them and whatever it calls them.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Folder {
    Home,
    Desktop,
    Documents,
    Downloads,
    Pictures,
    Music,
    Videos,
    /// What was deleted and can still be brought back.
    Trash,
}

impl Folder {
    pub const ALL: [Folder; 8] = [
        Folder::Home,
        Folder::Desktop,
        Folder::Documents,
        Folder::Downloads,
        Folder::Pictures,
        Folder::Music,
        Folder::Videos,
        Folder::Trash,
    ];

    /// How the AI names it.
    pub fn word(self) -> &'static str {
        match self {
            Folder::Home => "home",
            Folder::Desktop => "desktop",
            Folder::Documents => "documents",
            Folder::Downloads => "downloads",
            Folder::Pictures => "pictures",
            Folder::Music => "music",
            Folder::Videos => "videos",
            Folder::Trash => "trash",
        }
    }
}

/// Which one "open my downloads" and "show me the documents folder" mean. The words come without "please", "the" and "my".
pub(crate) fn read(words: &[&str]) -> Option<Folder> {
    let thing = match words {
        ["open", "up", thing @ ..] | ["show", "me", thing @ ..] | ["open" | "show", thing @ ..] => {
            thing
        }
        // "Go to downloads" is also said in a window for choosing a file, and means the folder there.
        _ => return None,
    };
    let thing = thing.strip_suffix(&["now"]).unwrap_or(thing);
    let thing = without_file_manager(thing);
    match thing {
        ["folder", name @ ..] | [name @ .., "folder" | "directory"] => called(name),
        name => alone(name),
    }
}

fn without_file_manager<'w, 'a>(words: &'w [&'a str]) -> &'w [&'a str] {
    const HERE: [&[&str]; 4] = [
        &["in", "finder"],
        &["in", "explorer"],
        &["in", "file", "explorer"],
        &["in", "file", "manager"],
    ];
    let mut without = HERE.iter().filter_map(|here| words.strip_suffix(*here));
    without.next().unwrap_or(words)
}

/// Clear without the word "folder". An app can be called "Music" or "Pictures", and "show the desktop" means the desktop itself.
fn alone(name: &[&str]) -> Option<Folder> {
    Some(match name {
        ["downloads"] => Folder::Downloads,
        ["documents"] => Folder::Documents,
        ["trash" | "bin"] | ["trash", "can" | "bin"] | ["recycle", "bin"] => Folder::Trash,
        _ => return None,
    })
}

fn called(name: &[&str]) -> Option<Folder> {
    Some(match name {
        ["home" | "user"] => Folder::Home,
        ["desktop"] => Folder::Desktop,
        ["document" | "documents"] => Folder::Documents,
        ["download" | "downloads"] => Folder::Downloads,
        ["picture" | "pictures"] => Folder::Pictures,
        ["music"] => Folder::Music,
        ["video" | "videos" | "movie" | "movies"] => Folder::Videos,
        ["trash"] | ["recycle", "bin"] => Folder::Trash,
        _ => return None,
    })
}
