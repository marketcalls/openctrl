//! Reads a finished file again, with nothing of what wrote it: the zip, and the XML in its parts.

use std::collections::BTreeMap;
use std::io::Read;

/// The parts by their names. The first name in the file comes along, because an app expects the list of kinds there.
pub struct Opened {
    pub parts: BTreeMap<String, Vec<u8>>,
    pub first: String,
}

/// Goes by the list at the end of the zip, as every app does, and compares it with what stands before each part.
pub fn open(bytes: &[u8]) -> Result<Opened, String> {
    let short = |at: usize| number(bytes, at, 2);
    let long = |at: usize| number(bytes, at, 4);
    let end = bytes.len().checked_sub(22).ok_or("too short")?;
    if long(end)? != 0x0605_4b50 {
        return Err("no end of the list".into());
    }
    let (many, size, mut at) = (short(end + 10)?, long(end + 12)?, long(end + 16)?);
    if at + size != end {
        return Err("the list does not end where the file ends".into());
    }
    let (mut parts, mut first, mut expected) = (BTreeMap::new(), String::new(), 0);
    for nth in 0..many {
        if long(at)? != 0x0201_4b50 {
            return Err(format!("no entry {nth}"));
        }
        let (way, crc, packed, whole) = (
            short(at + 10)?,
            long(at + 16)?,
            long(at + 20)?,
            long(at + 24)?,
        );
        let (name_length, begin) = (short(at + 28)?, long(at + 42)?);
        let name = bytes.get(at + 46..at + 46 + name_length).ok_or("a name")?;
        let name = String::from_utf8(name.to_vec()).map_err(|error| error.to_string())?;
        // The same twelve numbers stand before the content.
        let same = bytes.get(at + 6..at + 30) == bytes.get(begin + 4..begin + 28);
        if long(begin)? != 0x0403_4b50 || !same || begin != expected {
            return Err(format!(
                "{name} begins with something else than the list says"
            ));
        }
        let content = begin + 30 + name_length;
        expected = content + packed;
        let content = bytes.get(content..expected).ok_or("the content")?;
        let content = match way {
            0 => content.to_vec(),
            8 => inflated(content)?,
            _ => return Err(format!("{name} is packed in an unknown way")),
        };
        if content.len() != whole || checksum(&content) as usize != crc {
            return Err(format!("{name} is not what was packed"));
        }
        if nth == 0 {
            first.clone_from(&name);
        }
        if parts.insert(name.clone(), content).is_some() {
            return Err(format!("{name} is there twice"));
        }
        at += 46 + name_length;
    }
    Ok(Opened { parts, first })
}

fn number(bytes: &[u8], at: usize, length: usize) -> Result<usize, String> {
    let bytes = bytes.get(at..at + length).ok_or("it ends too early")?;
    Ok(bytes
        .iter()
        .rev()
        .fold(0, |sum, byte| sum << 8 | usize::from(*byte)))
}

fn inflated(content: &[u8]) -> Result<Vec<u8>, String> {
    let mut whole = Vec::new();
    let mut reader = flate2::read::DeflateDecoder::new(content);
    reader
        .read_to_end(&mut whole)
        .map_err(|error| error.to_string())?;
    Ok(whole)
}

/// By its definition, bit by bit.
fn checksum(content: &[u8]) -> u32 {
    !content.iter().fold(!0, |sum, byte| {
        (0..8).fold(sum ^ u32::from(*byte), |sum, _| {
            sum >> 1 ^ if sum & 1 == 1 { 0xEDB8_8320 } else { 0 }
        })
    })
}

/// A tag with all that is in it. Names have their short beginning, such as `a:t`.
#[derive(Clone, Debug, Default)]
pub struct Node {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<Node>,
    /// What stands directly in it.
    pub text: String,
}

impl Node {
    pub fn get(&self, attribute: &str) -> Option<&str> {
        let mut attributes = self.attributes.iter();
        let found = attributes.find(|(name, _)| name == attribute)?;
        Some(&found.1)
    }

    pub fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|it| it.name == name)
    }

    /// Down this way, by the first child with each name.
    pub fn at(&self, way: &[&str]) -> Option<&Node> {
        way.iter().try_fold(self, |node, name| node.child(name))
    }

    /// This one and everything below it, in order.
    pub fn all(&self) -> Vec<&Node> {
        let mut all = vec![self];
        all.extend(self.children.iter().flat_map(Node::all));
        all
    }

    pub fn named(&self, name: &str) -> Vec<&Node> {
        let all = self.all().into_iter();
        all.filter(|it| it.name == name).collect()
    }
}

/// Refuses what is not well formed: tags that do not match, an attribute twice, a name whose beginning is not explained, and signs
/// that the format forbids.
pub fn parse(bytes: &[u8]) -> Result<Node, String> {
    let text = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
    let forbidden = |letter: &char| matches!(*letter, '\0'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}');
    if let Some(letter) = text.chars().find(forbidden) {
        return Err(format!("the sign {:x} is in it", letter as u32));
    }
    let header = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
    let mut rest = text.strip_prefix(header).ok_or("no header")?;
    let mut open: Vec<Node> = vec![Node::default()];
    while let Some(at) = rest.find('<') {
        let (before, tag) = rest.split_at(at);
        let node = open.last_mut().ok_or("more ends than begins")?;
        node.text += &plain(before)?;
        let (tag, after) = tag[1..].split_once('>').ok_or("a tag without an end")?;
        rest = after;
        if let Some(name) = tag.strip_prefix('/') {
            let node = open.pop().ok_or("more ends than begins")?;
            if node.name != name {
                return Err(format!("{} ends with {name}", node.name));
            }
            open.last_mut()
                .ok_or("an end too many")?
                .children
                .push(node);
            continue;
        }
        let (tag, is_empty) = match tag.strip_suffix('/') {
            Some(tag) => (tag, true),
            None => (tag, false),
        };
        let node = begun(tag)?;
        is_explained(&node, &open)?;
        if is_empty {
            open.last_mut()
                .ok_or("nothing around it")?
                .children
                .push(node);
        } else {
            open.push(node);
        }
    }
    let (Some(mut around), 0) = (open.pop(), open.len()) else {
        return Err("something has no end".into());
    };
    if around.children.len() != 1 || !rest.trim().is_empty() || !around.text.trim().is_empty() {
        return Err("it is not one single tree".into());
    }
    Ok(around.children.remove(0))
}

fn begun(tag: &str) -> Result<Node, String> {
    let (name, mut rest) = tag.split_once(' ').unwrap_or((tag, ""));
    let mut attributes: Vec<(String, String)> = Vec::new();
    while !rest.trim().is_empty() {
        let (key, after) = rest.trim_start().split_once("=\"").ok_or(tag)?;
        let (value, after) = after.split_once('"').ok_or(tag)?;
        if attributes.iter().any(|(name, _)| name == key) || key.contains(' ') {
            return Err(format!("{key} in {tag}"));
        }
        attributes.push((key.to_owned(), plain(value)?));
        rest = after;
    }
    Ok(Node {
        name: name.to_owned(),
        attributes,
        ..Node::default()
    })
}

/// The beginning of a name needs an `xmlns` on this tag or on one around it.
fn is_explained(node: &Node, around: &[Node]) -> Result<(), String> {
    let keys = node.attributes.iter().map(|(key, _)| key);
    for name in keys.chain([&node.name]) {
        let Some((begin, _)) = name.split_once(':') else {
            continue;
        };
        let wanted = format!("xmlns:{begin}");
        let mut nodes = around.iter().chain([node]);
        if begin != "xmlns" && begin != "xml" && !nodes.any(|it| it.get(&wanted).is_some()) {
            return Err(format!("nobody explains {name}"));
        }
    }
    Ok(())
}

fn plain(text: &str) -> Result<String, String> {
    let mut parts = text.split('&');
    let mut plain = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let (name, after) = part.split_once(';').ok_or("& without an end")?;
        plain += match name {
            "amp" => "&",
            "lt" => "<",
            "gt" => ">",
            "quot" => "\"",
            _ => return Err(format!("&{name};")),
        };
        plain += after;
    }
    Ok(plain)
}
