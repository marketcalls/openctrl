//! What a person can see in a presentation file, whoever has saved it last. Many apps save a file once more as soon as it is open, each in
//! its own way: with other bytes, and with the same slides. Nobody has worked on that one.
//!
//! Only what certainly says nothing about the slides is left out here. So whatever this does not know counts as a change, and the work of
//! somebody is never taken for nothing.

use flate2::read::DeflateDecoder;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::io::Read;

/// The same text for two files that show the same. Nothing if it is no presentation, or if only its app can read it.
pub fn what_shows(file: &[u8]) -> Option<String> {
    let parts = Parts::of(file)?;
    let mut shown = Shown {
        parts: &parts,
        told: Vec::new(),
        text: String::new(),
    };
    shown.presentation()?;
    shown.beside_the_slides();
    Some(shown.text)
}

const PRESENTATION: &str = "ppt/presentation.xml";

struct Shown<'a> {
    parts: &'a Parts<'a>,
    /// Layouts and masters belong to many slides, and each is told once.
    told: Vec<String>,
    text: String,
}

impl Shown<'_> {
    fn presentation(&mut self) -> Option<()> {
        let whole = self.parts.tree(PRESENTATION)?;
        let links = self.parts.links(PRESENTATION);
        // A text takes everything, so writing into it never fails.
        for size in whole.all("sldSz") {
            let _ = write!(self.text, "{:?} by {:?} ", size.get("cx"), size.get("cy"));
        }
        for section in whole.all("section") {
            let _ = write!(self.text, "section {:?} ", section.get("name"));
        }
        for slide in whole.all("sldId") {
            // In a section, the same slide stands once more, without a link.
            if let Some(link) = slide.get("r:id") {
                self.part(&links.get(link)?.place)?;
            }
        }
        Some(())
    }

    /// With everything it is built on, each only once.
    fn part(&mut self, name: &str) -> Option<()> {
        if let Some(number) = self.told.iter().position(|it| it == name) {
            let _ = write!(self.text, "as {number} ");
            return Some(());
        }
        self.told.push(name.to_owned());
        let links = self.parts.links(name);
        self.parts.tree(name)?.tell(&mut self.text, &|link| {
            let link = links.get(link)?;
            Some(match self.parts.print(&link.place) {
                Some(print) => print,
                None => link.place.clone(),
            })
        });
        const BELOW: [&str; 4] = ["/slideLayout", "/slideMaster", "/theme", "/notesSlide"];
        for kind in BELOW {
            for link in links.values().filter(|it| it.kind.ends_with(kind)) {
                self.part(&link.place)?;
            }
        }
        Some(())
    }

    /// What somebody has written to others, and a layout that nobody uses yet.
    fn beside_the_slides(&mut self) {
        let layouts = self
            .parts
            .names()
            .filter(|it| it.contains("slideLayouts/slideLayout"));
        let _ = write!(self.text, "{} layouts ", layouts.count());
        for name in self.parts.names().filter(|it| it.contains("comment")) {
            let _ = write!(self.text, "{:?} ", self.parts.print(name));
        }
    }
}

/// Leads from one part to another.
struct Link {
    kind: String,
    /// From the top of the file, or an address on the internet.
    place: String,
}

/// One of the files that are packed in this one.
struct Part {
    way: usize,
    sum: usize,
    packed: usize,
    length: usize,
    begin: usize,
}

struct Parts<'a> {
    file: &'a [u8],
    all: BTreeMap<String, Part>,
}

impl<'a> Parts<'a> {
    /// By the list at the end. Somebody may have made it so that it leads nowhere.
    fn of(file: &'a [u8]) -> Option<Parts<'a>> {
        const END: &[u8] = b"PK\x05\x06";
        let end = file.windows(END.len()).rposition(|it| it == END)?;
        let (many, mut at) = (number(file, end + 10, 2)?, number(file, end + 16, 4)?);
        let mut all = BTreeMap::new();
        for _ in 0..many {
            let length = number(file, at + 28, 2)?;
            let more = number(file, at + 30, 2)? + number(file, at + 32, 2)?;
            let name = file.get(at + 46..at + 46 + length)?;
            let part = Part {
                way: number(file, at + 10, 2)?,
                sum: number(file, at + 16, 4)?,
                packed: number(file, at + 20, 4)?,
                length: number(file, at + 24, 4)?,
                begin: number(file, at + 42, 4)?,
            };
            all.insert(String::from_utf8(name.to_vec()).ok()?, part);
            at += 46 + length + more;
        }
        Some(Parts { file, all })
    }

    fn names(&self) -> impl Iterator<Item = &str> {
        self.all.keys().map(String::as_str)
    }

    /// The same for the same content.
    fn print(&self, name: &str) -> Option<String> {
        let part = self.all.get(name)?;
        Some(format!("{:x}-{}", part.sum, part.length))
    }

    fn text(&self, name: &str) -> Option<String> {
        /// In bytes. Two hundred full slides of openctrl have less all together, and a small file can unpack to one without an end.
        const LARGEST: usize = 50_000_000;
        let part = self.all.get(name).filter(|it| it.length <= LARGEST)?;
        // Before the content, the name stands once more, and what comes with it can have another length there.
        let names = number(self.file, part.begin + 26, 2)? + number(self.file, part.begin + 28, 2)?;
        let content = part.begin + 30 + names;
        let content = self.file.get(content..content + part.packed)?;
        let mut whole = Vec::new();
        match part.way {
            0 => whole.extend(content),
            8 => {
                let mut unpacked = DeflateDecoder::new(content).take(LARGEST as u64);
                unpacked.read_to_end(&mut whole).ok()?;
            }
            _ => return None,
        }
        String::from_utf8(whole).ok()
    }

    fn tree(&self, name: &str) -> Option<Tag> {
        Tag::read(&self.text(name)?)
    }

    /// By their short names. None if the part leads nowhere.
    fn links(&self, name: &str) -> BTreeMap<String, Link> {
        let (folder, file) = name.rsplit_once('/').unwrap_or(("", name));
        let list = self.tree(&format!("{folder}/_rels/{file}.rels"));
        let list = list.unwrap_or_default();
        let links = list.all("Relationship").into_iter().filter_map(|tag| {
            let to = tag.get("Target")?;
            let place = match tag.get("TargetMode") {
                Some("External") => to.to_owned(),
                _ => place(folder, to),
            };
            let kind = tag.get("Type")?.to_owned();
            Some((tag.get("Id")?.to_owned(), Link { kind, place }))
        });
        links.collect()
    }
}

fn number(file: &[u8], at: usize, length: usize) -> Option<usize> {
    let bytes = file.get(at..at + length)?.iter().rev();
    Some(bytes.fold(0, |sum, byte| sum << 8 | usize::from(*byte)))
}

/// From the top of the file, as the list of its parts has it.
fn place(folder: &str, to: &str) -> String {
    if let Some(from_the_top) = to.strip_prefix('/') {
        return from_the_top.to_owned();
    }
    let mut way: Vec<&str> = folder.split('/').collect();
    for step in to.split('/') {
        match step {
            ".." => drop(way.pop()),
            "." => {}
            step => way.push(step),
        }
    }
    way.join("/")
}

/// A tag with all that is in it. Without the short beginning of its name, which every app can choose.
#[derive(Default)]
struct Tag {
    name: String,
    attributes: BTreeMap<String, String>,
    inside: Vec<Tag>,
    text: String,
}

/// More tags inside each other are in no presentation.
const DEEPEST: usize = 100;
/// What an app needs for itself, with everything in it: marks of its own, and how a letter would look that nobody has typed yet.
const FOR_THE_APP: [&str; 2] = ["extLst", "endParaRPr"];
/// These say something only if something stands in them.
const FRAMES: [&str; 17] = [
    "avLst",
    "bodyPr",
    "cNvGraphicFramePr",
    "cNvGrpSpPr",
    "cNvPicPr",
    "cNvPr",
    "cNvSpPr",
    "custDataLst",
    "effectLst",
    "extraClrSchemeLst",
    "lstStyle",
    "nvPr",
    "objectDefaults",
    "pPr",
    "rPr",
    "spPr",
    "tcPr",
];
/// Names and numbers that nobody sees on a slide, what the spelling check thinks, and the language for it.
const UNSEEN: [&str; 12] = [
    "altLang",
    "bmk",
    "dirty",
    "err",
    "id",
    "kumimoji",
    "lang",
    "name",
    "noProof",
    "preserve",
    "smtClean",
    "userDrawn",
];

impl Tag {
    /// Nothing if it is not well formed.
    fn read(text: &str) -> Option<Tag> {
        let mut open = vec![Tag::default()];
        let mut rest = text;
        while let Some(at) = rest.find('<') {
            open.last_mut()?.text += &plain(&rest[..at])?;
            rest = &rest[at..];
            if let Some(after) = rest.strip_prefix("<!--") {
                rest = after.split_once("-->")?.1;
                continue;
            }
            if let Some(after) = rest.strip_prefix("<?") {
                rest = after.split_once("?>")?.1;
                continue;
            }
            let end = end_of(rest)?;
            let tag = &rest[1..end];
            rest = &rest[end + 1..];
            if let Some(name) = tag.strip_prefix('/') {
                let tag = open.pop().filter(|it| it.name == short(name.trim_end()))?;
                open.last_mut()?.inside.push(tag);
                continue;
            }
            let (tag, is_empty) = match tag.strip_suffix('/') {
                Some(tag) => (Tag::begun(tag)?, true),
                None => (Tag::begun(tag)?, false),
            };
            match is_empty {
                true => open.last_mut()?.inside.push(tag),
                false if open.len() > DEEPEST => return None,
                false => open.push(tag),
            }
        }
        let whole = open.pop()?;
        (open.is_empty() && whole.inside.len() == 1).then_some(whole)
    }

    fn begun(tag: &str) -> Option<Tag> {
        let (name, mut rest) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
        let mut attributes = BTreeMap::new();
        while let Some((key, after)) = rest.split_once('=') {
            let (key, after) = (key.trim(), after.trim_start());
            let mark = after.chars().next().filter(|it| ['"', '\''].contains(it))?;
            let (value, after) = after[1..].split_once(mark)?;
            rest = after;
            // A link has the same short name as a number that nobody sees.
            let key = match key.strip_prefix("r:") {
                Some(_) => key,
                None if key.starts_with("xmlns") || key.ends_with(":Ignorable") => continue,
                None => short(key),
            };
            attributes.insert(key.to_owned(), plain(value)?);
        }
        rest.trim().is_empty().then(|| Tag {
            name: short(name).to_owned(),
            attributes,
            ..Tag::default()
        })
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).map(String::as_str)
    }

    /// Everything with this name, in order.
    fn all(&self, name: &str) -> Vec<&Tag> {
        let mut all: Vec<_> = (self.name == name).then_some(self).into_iter().collect();
        all.extend(self.inside.iter().flat_map(|it| it.all(name)));
        all
    }

    /// `leads_to` says what is behind a link.
    fn tell(&self, text: &mut String, leads_to: &dyn Fn(&str) -> Option<String>) {
        if FOR_THE_APP.contains(&&*self.name) {
            return;
        }
        let mut inside = String::new();
        match &*self.name {
            "p" => self.tell_words(&mut inside, leads_to),
            _ => self
                .inside
                .iter()
                .for_each(|it| it.tell(&mut inside, leads_to)),
        }
        let seen = self
            .attributes
            .iter()
            .filter(|it| !UNSEEN.contains(&&**it.0));
        let mut about = String::new();
        for (name, value) in seen {
            let behind = name.starts_with("r:").then(|| leads_to(value)).flatten();
            let _ = write!(about, "{name}={:?} ", behind.as_ref().unwrap_or(value));
        }
        let words = match &*self.name {
            "t" => &*self.text,
            _ => self.text.trim(),
        };
        let says_nothing = inside.is_empty() && about.is_empty() && words.is_empty();
        if says_nothing && FRAMES.contains(&&*self.name) {
            return;
        }
        let _ = write!(text, "{}({about}{words:?}{inside})", self.name);
    }

    /// A paragraph. An app cuts its words where the spelling check has found something, and both halves look the same.
    fn tell_words(&self, text: &mut String, leads_to: &dyn Fn(&str) -> Option<String>) {
        let mut before: Option<(String, String)> = None;
        let end = |before: Option<(String, String)>, text: &mut String| {
            if let Some((look, words)) = before.filter(|it| !it.1.is_empty()) {
                let _ = write!(text, "r({look}{words:?})");
            }
        };
        for tag in &self.inside {
            if tag.name != "r" {
                end(before.take(), text);
                tag.tell(text, leads_to);
                continue;
            }
            let (mut look, mut words) = (String::new(), String::new());
            for part in &tag.inside {
                match &*part.name {
                    "t" => words += &part.text,
                    _ => part.tell(&mut look, leads_to),
                }
            }
            match &mut before {
                Some((same, all)) if *same == look => *all += &words,
                _ => end(before.replace((look, words)), text),
            }
        }
        end(before, text);
    }
}

/// Where the tag at the beginning ends. A value can have the same sign in it.
fn end_of(text: &str) -> Option<usize> {
    let mut inside = None;
    for (at, sign) in text.char_indices() {
        match (inside, sign) {
            (None, '>') => return Some(at),
            (None, '"' | '\'') => inside = Some(sign),
            (Some(mark), sign) if mark == sign => inside = None,
            _ => {}
        }
    }
    None
}

fn short(name: &str) -> &str {
    name.rsplit_once(':').map_or(name, |(_, name)| name)
}

fn plain(text: &str) -> Option<String> {
    let mut parts = text.split('&');
    let mut plain = parts.next()?.to_owned();
    for part in parts {
        let (name, after) = part.split_once(';')?;
        let sign = match name {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ => {
                let number = name.strip_prefix('#')?;
                let number = match number.strip_prefix(['x', 'X']) {
                    Some(number) => u32::from_str_radix(number, 16).ok()?,
                    None => number.parse().ok()?,
                };
                char::from_u32(number)?
            }
        };
        plain.push(sign);
        plain += after;
    }
    Some(plain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::zip::Zip;
    use crate::tests::made;
    use crate::tests::reader::open;
    use crate::tests::samples::{ENGLISH, HINDI, river};
    use openctrl_core::slides::Look;

    type Files = BTreeMap<String, Vec<u8>>;

    fn packed(parts: &Files) -> Vec<u8> {
        let mut zip = Zip::default();
        // In another order, and nothing gets smaller.
        for (name, content) in parts.iter().rev() {
            zip.add(name, content, true).unwrap();
        }
        zip.finish().unwrap()
    }

    fn changed(parts: &Files, name: &str, from: &str, to: &str) -> Files {
        let mut parts = parts.clone();
        let part = parts.get_mut(name).unwrap();
        let text = String::from_utf8(part.clone()).unwrap();
        assert!(text.contains(from), "{name} has no {from}");
        *part = text.replacen(from, to, 1).into_bytes();
        parts
    }

    /// As an app saves it, with everything that it adds on its own.
    fn saved_again(parts: &Files) -> Files {
        let mut all = Files::new();
        for (name, content) in parts {
            let is_page = name.ends_with(".xml") && name.starts_with("ppt/slides/");
            let mut content = content.clone();
            if is_page {
                let text = String::from_utf8(content).unwrap();
                let word = text.split("<a:t>").nth(1).unwrap().split("</a:t>").next();
                let word = word.unwrap();
                let first: String = word.chars().take(2).collect();
                // Only a text that stands in a run of its own can be cut.
                let text = text.replacen(
                    &format!("<a:t>{word}</a:t></a:r>"),
                    &format!(
                        "<a:t>{first}</a:t></a:r><a:r>LOOK<a:t>{}</a:t></a:r>",
                        &word[first.len()..]
                    ),
                    1,
                );
                let look = text.split("<a:r>").nth(1).unwrap();
                let look = look.split("<a:t>").next().unwrap().to_owned();
                content = text
                    .replace("LOOK", &look.replace("<a:rPr ", "<a:rPr err=\"1\" "))
                    .replace("<a:rPr ", "<a:rPr dirty='0' ")
                    .replace("</a:p>", "<a:endParaRPr lang=\"en-US\" sz=\"1800\" /></a:p>")
                    .replace(
                        "</p:cSld>",
                        "</p:cSld><p:extLst><p:ext uri=\"{7}\"><x:mark xmlns:x=\"y\" val=\"8 &gt; 7\"/></p:ext></p:extLst>",
                    )
                    .into_bytes();
            }
            all.insert(name.clone(), content);
        }
        all.insert("docProps/app.xml".into(), b"<Properties/>".to_vec());
        all.insert("customXml/item1.xml".into(), b"<cloud>77</cloud>".to_vec());
        all
    }

    #[test]
    fn an_app_that_saves_it_once_more_changes_nothing() {
        for texts in [ENGLISH, HINDI] {
            let bytes = made(&texts.presentation(Look::Day)).bytes;
            let parts = open(&bytes).unwrap().parts;
            let shown = what_shows(&bytes).unwrap();
            let again = packed(&saved_again(&parts));
            assert!(again != bytes);
            assert!(what_shows(&again).unwrap() == shown, "{}", texts.language);
        }
    }

    #[test]
    fn everything_that_somebody_does_counts() {
        let parts = open(&made(&ENGLISH.presentation(Look::Day)).bytes)
            .unwrap()
            .parts;
        let shown = |parts: &Files| what_shows(&packed(parts));
        let before = shown(&parts).unwrap();
        let first = |begins: &str, holds: &str| {
            let is_it = |it: &&String| {
                it.starts_with(begins) && String::from_utf8_lossy(&parts[*it]).contains(holds)
            };
            parts.keys().find(is_it).unwrap().clone()
        };
        let two = "ppt/slides/slide2.xml";
        let with_color = first("ppt/slides/slide", "val=\"accent1\"");
        let notes = first("ppt/notesSlides/notes", "</a:t>");
        let (theme, master) = ("ppt/theme/theme1.xml", "ppt/slideMasters/slideMaster1.xml");
        let a_place = "<p:spPr><a:xfrm><a:off x=\"1\" y=\"2\"/></a:xfrm></p:spPr>";
        let moves = "</p:cSld><p:timing><p:tnLst/></p:timing>";
        let twice = "<p:sldId id=\"999\" r:id=\"rId2\"/><p:sldId id=\"256\"";
        let works = [
            ("a word", two, "</a:t>", " more</a:t>"),
            ("a space", two, "</a:t>", " </a:t>"),
            ("bold", two, "<a:rPr ", "<a:rPr b=\"1\" "),
            ("a color", &with_color, "\"accent1\"", "\"accent2\""),
            ("a new line", two, "</a:p>", "</a:p><a:p/>"),
            ("a place", two, "<p:spPr/>", a_place),
            ("hidden", two, "<p:sld ", "<p:sld show=\"0\" "),
            ("moves", two, "</p:cSld>", moves),
            ("the notes", &notes, "</a:t>", " more</a:t>"),
            ("other colors", theme, "<a:accent1>", "<a:accent1><a:x/>"),
            ("the master", master, "<a:off x=\"", "<a:off x=\"1"),
            ("another size", PRESENTATION, "sldSz cx=\"", "sldSz cx=\"1"),
            ("one more", PRESENTATION, "<p:sldId id=\"256\"", twice),
        ];
        let works = works.map(|(what, name, from, to)| (what, changed(&parts, name, from, to)));
        let mut works = Vec::from(works);
        let picture = parts.keys().find(|it| it.starts_with("ppt/media/"));
        let mut other = parts.clone();
        let mut bytes = river().unwrap();
        bytes.push(7);
        other.insert(picture.unwrap().clone(), bytes);
        works.push(("another picture", other));
        let mut with_comment = parts.clone();
        with_comment.insert("ppt/comments/comment1.xml".into(), b"<p:cmLst/>".to_vec());
        works.push(("a comment", with_comment));
        for (what, work) in works {
            let after = shown(&work);
            assert!(after.is_some(), "{what}: it cannot be read");
            assert!(after.as_ref() != Some(&before), "{what}");
        }
        let mut half = parts.clone();
        half.remove("ppt/slides/slide1.xml");
        assert_eq!(shown(&half), None);
    }

    /// Somebody else may have put any file there.
    #[test]
    fn what_is_no_presentation_shows_nothing() {
        let bytes = made(&ENGLISH.presentation(Look::Day)).bytes;
        for part in [
            &b""[..],
            b"PK\x05\x06",
            b"words",
            &bytes[..bytes.len() / 2],
            &bytes[9..],
        ] {
            assert_eq!(what_shows(part), None);
        }
        let deep = format!("{}{}", "<a>".repeat(200), "</a>".repeat(200));
        for text in [
            "",
            "<a>",
            "<a></b>",
            "</a>",
            "<a b=c/>",
            "<a b='c/>",
            "<a>&what;</a>",
            &deep,
        ] {
            assert!(Tag::read(text).is_none(), "{text}");
        }
    }
}
