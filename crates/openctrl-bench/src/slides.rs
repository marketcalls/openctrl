//! Reads what stands on the slides of a file `.pptx`. Written only from the public description of the format, and not with the part of
//! openctrl that writes such files, because a mistake in both would prove nothing.

use crate::task::Sheet;
use flate2::read::DeflateDecoder;
use std::io::Read;

/// One slide, as a person would read it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Slide {
    /// Every paragraph, in the order of the file. The title comes first, and the name and the number at the foot last.
    pub texts: Vec<String>,
    /// The cells of its tables, which are among the texts, too.
    pub cells: Vec<String>,
    /// What only the speaker sees.
    pub notes: Vec<String>,
}

/// The slides in the order in which they are shown. Nothing if it is no whole presentation.
pub fn read(file: &[u8]) -> Option<Vec<Slide>> {
    let parts = parts(file)?;
    let part = |name: &str| {
        let found = parts.iter().find(|(known, _)| known == name)?;
        String::from_utf8(found.1.clone()).ok()
    };
    let (order, places) = (
        part("ppt/presentation.xml")?,
        part("ppt/_rels/presentation.xml.rels")?,
    );
    let slides = tags(&order, "p:sldId").map(|slide| {
        let id = value(slide, "r:id")?;
        let name = target(&places, |it| value(it, "Id").as_deref() == Some(&id))?;
        let name = name.strip_prefix("slides/")?;
        let xml = part(&format!("ppt/slides/{name}"))?;
        // It may have no links at all, and then it has no notes.
        let links = part(&format!("ppt/slides/_rels/{name}.rels")).unwrap_or_default();
        let notes = target(&links, |it| {
            value(it, "Type").is_some_and(|kind| kind.ends_with("/notesSlide"))
        });
        let notes = match notes {
            Some(place) => notes_of(&part(&format!("ppt/{}", place.strip_prefix("../")?))?),
            None => Vec::new(),
        };
        let tables = inside(&xml, "<a:tbl>", "</a:tbl>");
        Some(Slide {
            texts: paragraphs(&xml),
            cells: tables.flat_map(paragraphs).collect(),
            notes,
        })
    });
    slides.collect()
}

/// The files of the pictures on all slides, in no certain order. Nothing if it is no whole presentation.
pub fn pictures(file: &[u8]) -> Option<Vec<Vec<u8>>> {
    let all = parts(file)?.into_iter();
    let pictures = all.filter(|(name, _)| name.starts_with("ppt/media/"));
    Some(pictures.map(|(_, picture)| picture).collect())
}

/// Where the first of these links leads to.
fn target(links: &str, is_it: impl Fn(&str) -> bool) -> Option<String> {
    let link = tags(links, "Relationship").find(|it| is_it(it))?;
    value(link, "Target")
}

/// The page with the notes also shows the slide and its number, each in a shape of its own.
fn notes_of(xml: &str) -> Vec<String> {
    let mut shapes = inside(xml, "<p:sp>", "</p:sp>");
    let text =
        shapes.find(|it| tags(it, "p:ph").any(|it| value(it, "type").as_deref() == Some("body")));
    text.map(paragraphs).unwrap_or_default()
}

fn inside<'a>(xml: &'a str, begin: &'a str, end: &'a str) -> impl Iterator<Item = &'a str> {
    let parts = xml.split(begin).skip(1);
    parts.filter_map(move |it| it.split(end).next())
}

fn paragraphs(xml: &str) -> Vec<String> {
    let all = xml
        .split("</a:p>")
        .map(|paragraph| plain(&inside(paragraph, "<a:t>", "</a:t>").collect::<String>()));
    all.filter(|it| !it.trim().is_empty()).collect()
}

/// What stands inside each tag with this name.
fn tags<'a>(xml: &'a str, name: &str) -> impl Iterator<Item = &'a str> {
    let begins = format!("<{name} ");
    let parts: Vec<_> = xml.split(&*begins).skip(1).collect();
    parts.into_iter().filter_map(|it| it.split('>').next())
}

fn value(tag: &str, name: &str) -> Option<String> {
    let tag = format!(" {tag}");
    let (_, value) = tag.split_once(&format!(" {name}=\""))?;
    Some(plain(value.split_once('"')?.0))
}

fn plain(text: &str) -> String {
    const SIGNS: [(&str, &str); 5] = [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&apos;", "'"),
        ("&amp;", "&"),
    ];
    let replaced = |text: String, (sign, means): &(&str, &str)| text.replace(sign, means);
    SIGNS.iter().fold(text.into(), replaced)
}

/// The parts of the zip with their names, by the list at its end.
fn parts(file: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    const END: &[u8] = b"PK\x05\x06";
    let end = file.windows(4).rposition(|it| it == END)?;
    let (many, mut at) = (number(file, end + 10, 2)?, number(file, end + 16, 4)?);
    let mut all = Vec::new();
    for _ in 0..many {
        let (way, packed) = (number(file, at + 10, 2)?, number(file, at + 20, 4)?);
        let length = number(file, at + 28, 2)?;
        let more = number(file, at + 30, 2)? + number(file, at + 32, 2)?;
        let begin = number(file, at + 42, 4)?;
        let name = file.get(at + 46..at + 46 + length)?.to_vec();
        // Before the content, both lengths stand once more, and the second one can be another.
        let content = begin + 30 + number(file, begin + 26, 2)? + number(file, begin + 28, 2)?;
        let content = file.get(content..content + packed)?;
        let content = match way {
            0 => content.to_vec(),
            8 => {
                let mut whole = Vec::new();
                DeflateDecoder::new(content).read_to_end(&mut whole).ok()?;
                whole
            }
            _ => return None,
        };
        all.push((String::from_utf8(name).ok()?, content));
        at += 46 + length + more;
    }
    Some(all)
}

fn number(file: &[u8], at: usize, length: usize) -> Option<usize> {
    let bytes = file.get(at..at + length)?.iter().rev();
    Some(bytes.fold(0, |sum, byte| sum << 8 | usize::from(*byte)))
}

/// A file with these slides that only [`read`] needs to understand, for the proof. No app would open it.
pub(crate) fn pretend(sheets: &[Sheet]) -> Vec<u8> {
    let text = |text: &str| format!("<a:p><a:r><a:t>{text}</a:t></a:r></a:p>");
    let (mut order, mut places) = (String::new(), String::new());
    let mut parts = Vec::new();
    for (number, sheet) in (1..).zip(sheets) {
        order += &format!("<p:sldId id=\"{number}\" r:id=\"rId{number}\"/>");
        places +=
            &format!("<Relationship Id=\"rId{number}\" Target=\"slides/slide{number}.xml\"/>");
        let cells: String = sheet.cells.iter().map(|it| text(it)).collect();
        let slide = format!("{}<a:tbl>{cells}</a:tbl>", text(sheet.title));
        parts.push((format!("ppt/slides/slide{number}.xml"), slide));
    }
    parts.push(("ppt/presentation.xml".into(), order));
    parts.push(("ppt/_rels/presentation.xml.rels".into(), places));
    zip(&parts)
}

fn zip(parts: &[(String, String)]) -> Vec<u8> {
    let (mut file, mut list) = (Vec::new(), Vec::new());
    let bytes = |number: usize, length: usize| number.to_le_bytes()[..length].to_vec();
    for (name, content) in parts {
        let sizes = [
            bytes(content.len(), 4),
            bytes(content.len(), 4),
            bytes(name.len(), 2),
        ];
        // Made with version 2, not packed, without a time and a sum.
        let about = [vec![20, 0], vec![0; 12], sizes.concat(), vec![0; 2]].concat();
        list.extend(
            [
                &b"PK\x01\x02\x14\0"[..],
                &about,
                &[0; 10],
                &bytes(file.len(), 4),
            ]
            .concat(),
        );
        list.extend(name.as_bytes());
        file.extend(
            [
                b"PK\x03\x04",
                &about[..],
                name.as_bytes(),
                content.as_bytes(),
            ]
            .concat(),
        );
    }
    let (begin, length, many) = (file.len(), list.len(), bytes(parts.len(), 2));
    file.extend(list);
    file.extend(
        [
            b"PK\x05\x06\0\0\0\0",
            &many[..],
            &many,
            &bytes(length, 4),
            &bytes(begin, 4),
            &[0; 2],
        ]
        .concat(),
    );
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_put_into_a_file_is_read() {
        let sheets = [
            Sheet {
                title: "Tea &amp; water",
                cells: &[],
            },
            Sheet {
                title: "Two cups",
                cells: &["200", "500"],
            },
        ];
        let file = pretend(&sheets);
        let slides = read(&file).unwrap();
        assert_eq!(slides[0].texts, ["Tea & water"]);
        assert!(slides[0].cells.is_empty());
        assert_eq!(slides[1].texts, ["Two cups", "200", "500"]);
        assert_eq!(slides[1].cells, ["200", "500"]);
        assert_eq!(slides.len(), 2);
    }

    /// It may be read while it is being written.
    #[test]
    fn half_a_file_is_none() {
        let file = pretend(&[Sheet {
            title: "Tea",
            cells: &[],
        }]);
        for end in 0..file.len() - 2 {
            assert_eq!(read(&file[..end]), None, "{end}");
        }
        assert_eq!(read(b"no presentation at all"), None);
    }
}
