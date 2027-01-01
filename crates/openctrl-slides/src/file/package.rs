//! The parts of a file, what kind each of them is, and which of them leads to which. An app opens only what is listed and linked.

use super::xml::{HEADER, safe};
use super::zip::{TooLarge, Zip};
use std::collections::BTreeMap;

const KINDS: &str = "application/vnd.openxmlformats-officedocument.";
const PACKAGE: &str = "application/vnd.openxmlformats-package.";
/// What a link leads to, in the words of the format.
const TO: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/";
const TO_ABOUT: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";

/// What a part is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Presentation,
    PresentationSettings,
    ViewSettings,
    TableStyles,
    Theme,
    SlideMaster,
    SlideLayout,
    Slide,
    NotesMaster,
    NotesSlide,
    /// Title and number of slides.
    About,
    AboutApp,
    /// Known by its ending, and packed already.
    Picture(crate::picture::Kind),
}

impl Kind {
    /// The name of the kind, and what a link to such a part says. Without the beginning that nearly all have.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Kind::Presentation => ("presentationml.presentation.main+xml", "officeDocument"),
            Kind::PresentationSettings => ("presentationml.presProps+xml", "presProps"),
            Kind::ViewSettings => ("presentationml.viewProps+xml", "viewProps"),
            Kind::TableStyles => ("presentationml.tableStyles+xml", "tableStyles"),
            Kind::Theme => ("theme+xml", "theme"),
            Kind::SlideMaster => ("presentationml.slideMaster+xml", "slideMaster"),
            Kind::SlideLayout => ("presentationml.slideLayout+xml", "slideLayout"),
            Kind::Slide => ("presentationml.slide+xml", "slide"),
            Kind::NotesMaster => ("presentationml.notesMaster+xml", "notesMaster"),
            Kind::NotesSlide => ("presentationml.notesSlide+xml", "notesSlide"),
            Kind::About => ("core-properties+xml", ""),
            Kind::AboutApp => ("extended-properties+xml", "extended-properties"),
            Kind::Picture(_) => ("", "image"),
        }
    }

    fn link(self) -> String {
        match self {
            Kind::About => TO_ABOUT.to_owned(),
            kind => format!("{TO}{}", kind.words().1),
        }
    }
}

struct Part {
    kind: Kind,
    content: Vec<u8>,
}

/// Names are paths from the top of the file, such as `ppt/presentation.xml`. The empty name is the file itself.
#[derive(Default)]
pub struct Package {
    /// Sorted by name, so that the same content always gives the same file.
    parts: BTreeMap<String, Part>,
    links: BTreeMap<String, Vec<(Kind, String)>>,
}

impl Package {
    pub fn add(&mut self, name: &str, kind: Kind, content: impl Into<Vec<u8>>) {
        let content = content.into();
        self.parts.insert(name.to_owned(), Part { kind, content });
    }

    /// Leads from one part to another one, and gives the name under which the first one calls it.
    pub fn link(&mut self, from: &str, kind: Kind, to: &str) -> String {
        let links = self.links.entry(from.to_owned()).or_default();
        links.push((kind, to.to_owned()));
        format!("rId{}", links.len())
    }

    pub fn finish(self) -> Result<Vec<u8>, TooLarge> {
        let mut zip = Zip::default();
        // An app finds out with the first part what it has before it.
        zip.add("[Content_Types].xml", self.kinds().as_bytes(), false)?;
        for (from, links) in &self.links {
            let (folder, name) = split(from);
            let links = links_xml(from, links);
            zip.add(
                &format!("{folder}_rels/{name}.rels"),
                links.as_bytes(),
                false,
            )?;
        }
        for (name, part) in &self.parts {
            let is_packed = matches!(part.kind, Kind::Picture(_));
            zip.add(name, &part.content, is_packed)?;
        }
        zip.finish()
    }

    fn kinds(&self) -> String {
        let mut endings = BTreeMap::from([
            ("rels", format!("{PACKAGE}relationships+xml")),
            ("xml", "application/xml".to_owned()),
        ]);
        let mut parts = String::new();
        for (name, part) in &self.parts {
            let begin = match part.kind {
                Kind::Picture(kind) => {
                    let ending = kind.ending();
                    endings.insert(ending, format!("image/{ending}"));
                    continue;
                }
                Kind::About => PACKAGE,
                _ => KINDS,
            };
            let kind = part.kind.words().0;
            parts += &format!(r#"<Override PartName="/{name}" ContentType="{begin}{kind}"/>"#);
        }
        let endings: String = endings
            .iter()
            .map(|(ending, kind)| {
                format!(r#"<Default Extension="{ending}" ContentType="{kind}"/>"#)
            })
            .collect();
        format!(
            r#"{HEADER}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">{endings}{parts}</Types>"#
        )
    }
}

fn links_xml(from: &str, links: &[(Kind, String)]) -> String {
    let link = |(number, (kind, to)): (usize, &(Kind, String))| {
        let (kind, to) = (kind.link(), safe(&way(from, to)));
        format!(r#"<Relationship Id="rId{number}" Type="{kind}" Target="{to}"/>"#)
    };
    let links: String = (1..).zip(links).map(link).collect();
    format!(
        r#"{HEADER}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{links}</Relationships>"#
    )
}

/// The folder with a slash at its end, and the name in it.
fn split(path: &str) -> (&str, &str) {
    path.split_at(path.rfind('/').map_or(0, |at| at + 1))
}

/// How one part calls another one: from its own folder, as the app itself writes it.
fn way(from: &str, to: &str) -> String {
    let (mut folder, mut rest) = (split(from).0, to);
    while let Some((same, left)) = folder.split_once('/') {
        let Some(after) = rest.strip_prefix(same).and_then(|it| it.strip_prefix('/')) else {
            break;
        };
        (folder, rest) = (left, after);
    }
    "../".repeat(folder.matches('/').count()) + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_goes_from_the_folder_of_its_part() {
        for (from, to, expected) in [
            ("", "ppt/presentation.xml", "ppt/presentation.xml"),
            (
                "ppt/presentation.xml",
                "ppt/slides/slide1.xml",
                "slides/slide1.xml",
            ),
            (
                "ppt/slides/slide1.xml",
                "ppt/media/image1.png",
                "../media/image1.png",
            ),
            (
                "ppt/slides/slide1.xml",
                "ppt/slides/slide2.xml",
                "slide2.xml",
            ),
        ] {
            assert_eq!(way(from, to), expected);
        }
    }
}
