//! Which font the letters come from.

use super::Words;
use super::lines::Wish;
use super::signs::Signs;
use cosmic_text::fontdb::{FaceInfo, ID};
use cosmic_text::{FontSystem, Weight};
use std::collections::HashMap;
use std::sync::Arc;

/// Those that the systems use for their own windows, and then those that nearly every computer has.
const USUAL: [&str; 11] = [
    ".SF NS",
    "System Font",
    "Segoe UI",
    "Inter",
    "Cantarell",
    "Ubuntu",
    "Noto Sans",
    "DejaVu Sans",
    "Liberation Sans",
    "Helvetica Neue",
    "Arial",
];

/// So many different words are kept. The marks of a picture fit in there, also while one of them is changed.
const KEPT: usize = 200;

pub struct Fonts {
    pub system: FontSystem,
    pub signs: Signs,
    /// The font with colored signs.
    pub emoji: Option<String>,
    usual: Option<String>,
    weights: HashMap<(String, bool), Strength>,
    /// The ones that were used last are at the end.
    words: Vec<(Wish, Arc<Words>)>,
}

/// How the letters of a font are asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strength {
    pub weight: Weight,
    /// The font has no bold letters, so they are made.
    pub made: bool,
}

impl Fonts {
    pub fn new(system: FontSystem) -> Fonts {
        let usual = usual(&system);
        let emoji = emoji(&system);
        Fonts {
            system,
            emoji,
            signs: Signs::default(),
            usual,
            weights: HashMap::new(),
            words: Vec::new(),
        }
    }

    pub fn names(&self) -> Vec<String> {
        let faces = self.system.db().faces();
        let mut names: Vec<String> = faces
            .filter_map(|face| face.families.first())
            .map(|(name, _)| name.clone())
            // Those belong to the system, and nobody knows them by these names.
            .filter(|name| !name.starts_with('.'))
            .collect();
        names.sort_by_key(|name| name.to_lowercase());
        names.dedup();
        names
    }

    pub fn words(&mut self, wish: Wish) -> Arc<Words> {
        if let Some(at) = self.words.iter().rposition(|(other, _)| *other == wish) {
            let found = self.words.remove(at);
            let words = found.1.clone();
            self.words.push(found);
            return words;
        }
        let words = Arc::new(self.set(&wish));
        if self.words.len() >= KEPT {
            self.words.drain(..KEPT / 4);
        }
        self.words.push((wish, words.clone()));
        words
    }

    /// The first one of the wanted fonts that is on this computer, or else the one of the system. `wanted` can name several with
    /// commas between them. Nothing if this computer has no font at all.
    pub fn family(&self, wanted: Option<&str>) -> Option<String> {
        let wanted = wanted.unwrap_or_default().split(',');
        let found = wanted
            .map(|name| name.trim().trim_matches(['"', '\'']))
            .filter(|name| !name.is_empty())
            .find_map(|name| named(&self.system, name));
        found.or_else(|| self.usual.clone())
    }

    /// How to ask this font for bold letters, or for the usual ones.
    pub fn strength(&mut self, family: &str, bold: bool) -> Strength {
        let key = (family.to_owned(), bold);
        if let Some(known) = self.weights.get(&key) {
            return *known;
        }
        let strength = self.find_strength(family, bold);
        self.weights.insert(key, strength);
        strength
    }

    fn find_strength(&mut self, family: &str, bold: bool) -> Strength {
        let wanted = if bold { Weight::BOLD } else { Weight::NORMAL };
        let of_family = self.system.db().faces().filter(|face| has(face, family));
        let faces: Vec<(ID, Weight)> = of_family.map(|face| (face.id, face.weight)).collect();
        let natural = |weight| Strength {
            weight,
            made: false,
        };
        if faces.iter().any(|(_, weight)| *weight == wanted)
            || faces.iter().any(|(id, _)| self.reaches(*id, wanted))
        {
            return natural(wanted);
        }
        let nearest = |to: Weight, least: u16| {
            let weights = faces.iter().map(|(_, weight)| *weight);
            weights
                .filter(|weight| weight.0 >= least)
                .min_by_key(|weight| weight.0.abs_diff(to.0))
        };
        if let Some(strong) = nearest(wanted, 600).filter(|_| bold) {
            return natural(strong);
        }
        Strength {
            weight: nearest(Weight::NORMAL, 0).unwrap_or(Weight::NORMAL),
            made: bold,
        }
    }

    /// Whether one file holds the letters in every strength up to this one.
    fn reaches(&mut self, id: ID, weight: Weight) -> bool {
        let axis = u32::from_be_bytes(*b"wght");
        let Some(font) = self.system.get_font(id, weight) else {
            return false;
        };
        let found = font.as_swash().variations().find_by_tag(axis);
        found.is_some_and(|axis| {
            (axis.min_value()..=axis.max_value()).contains(&f32::from(weight.0))
        })
    }

    /// The name of the font that a letter came from. Nothing if that is this one.
    pub fn name_of(&self, id: ID, usual: &str) -> Option<String> {
        let face = self.system.db().face(id).filter(|face| !has(face, usual))?;
        face.families.first().map(|(name, _)| name.clone())
    }

    /// How far the letters of a font go up and down from their line, as parts of their size.
    pub fn height(&mut self, family: &str, strength: Strength) -> (f32, f32) {
        let faces = self.system.db().faces();
        let id = faces
            .filter(|face| has(face, family))
            .min_by_key(|face| face.weight.0.abs_diff(strength.weight.0))
            .map(|face| face.id);
        let font = id.and_then(|id| self.system.get_font(id, strength.weight));
        let parts = font.map(|font| {
            let metrics = font.metrics();
            let size = f32::from(metrics.units_per_em.max(1));
            (metrics.ascent / size, -metrics.descent / size)
        });
        parts
            .filter(|(up, down)| up + down > 0.0)
            .unwrap_or((0.9, 0.25))
    }
}

fn has(face: &FaceInfo, family: &str) -> bool {
    face.families.iter().any(|(name, _)| name == family)
}

/// The name as the font itself writes it. People do not say capitals.
fn named(system: &FontSystem, wanted: &str) -> Option<String> {
    let mut names = system.db().faces().flat_map(|face| &face.families);
    let same = names.find(|(name, _)| name.eq_ignore_ascii_case(wanted));
    same.map(|(name, _)| name.clone())
}

fn usual(system: &FontSystem) -> Option<String> {
    let known = USUAL.iter().find_map(|name| named(system, name));
    known.or_else(|| {
        let faces = || system.db().faces();
        let plain = faces().find(|face| !face.monospaced);
        let face = plain.or_else(|| faces().next())?;
        face.families.first().map(|(name, _)| name.clone())
    })
}

/// On Linux there can also be one without colors, which is called so in its name.
fn emoji(system: &FontSystem) -> Option<String> {
    let names = || system.db().faces().filter_map(|face| face.families.first());
    let found = |with: &str| names().find(|(name, _)| name.contains(with));
    let found = found("Color Emoji").or_else(|| found("Emoji"))?;
    Some(found.0.clone())
}
