//! Where a presentation is and what it is called, in words.

use crate::folder::Folder;
use std::path::Path;

/// For the person, if nobody has opened it: "“Maps” is in Documents, with 10 slides."
pub fn where_it_is(file: &Path, folder: Option<Folder>, many: usize) -> String {
    let (name, place) = (name_of(file), is_in(folder));
    format!("\u{201c}{name}\u{201d} is {place}, with {}.", slides(many))
}

/// For the person and for the AI. The whole path has the name of the person in it.
pub(crate) fn is_in(folder: Option<Folder>) -> &'static str {
    match folder {
        Some(Folder::Documents) => "in Documents",
        Some(Folder::Downloads) => "in Downloads",
        Some(Folder::Home) => "in the home folder",
        // They keep their documents somewhere else since it was written.
        _ => "in the folder where it was before",
    }
}

/// Of a file, without its folder and its ending.
pub(crate) fn name_of(file: &Path) -> &str {
    let name = file.file_stem().and_then(|it| it.to_str());
    name.unwrap_or("presentation")
}

/// A person can say the ending as well, and the AI writes it. Without this, the file would have it twice.
pub fn without_ending(name: &str) -> &str {
    let mut name = name.trim();
    while let Some((before, ending)) = name.rsplit_once('.') {
        let is_ending = ["pptx", "ppt"]
            .iter()
            .any(|it| ending.eq_ignore_ascii_case(it));
        // "How to open a .pptx" is a name, and the ending belongs to it.
        if !is_ending || before.ends_with(char::is_whitespace) {
            break;
        }
        name = before;
    }
    name
}

pub(crate) fn slides(many: usize) -> String {
    match many {
        1 => "1 slide".into(),
        many => format!("{many} slides"),
    }
}
