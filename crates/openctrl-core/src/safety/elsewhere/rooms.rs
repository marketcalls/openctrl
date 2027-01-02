//! The rooms of a home, as people and apps call them.

use crate::spoken::plain_words;
use crate::spoken::usual::sounds_like;

/// Parts of a home that one word can mean. In some homes the hall is the living room, and in some one eats in the kitchen.
const KITCHEN: u16 = 1;
const DINING: u16 = 1 << 1;
const LIVING: u16 = 1 << 2;
const HALL: u16 = 1 << 3;
const BED: u16 = 1 << 4;
const SPARE: u16 = 1 << 5;
const BATH: u16 = 1 << 6;
const OFFICE: u16 = 1 << 7;
const OUTSIDE: u16 = 1 << 8;
const GARAGE: u16 = 1 << 9;
const CELLAR: u16 = 1 << 10;
const ATTIC: u16 = 1 << 11;
const LAUNDRY: u16 = 1 << 12;

/// What it can mean, how openctrl calls it, and what it is called in English, Hindi and Tamil, parted by commas. In Tamil, "in" is
/// the end of the word.
const ROOMS: &[(u16, &str, &str)] = &[
    (
        KITCHEN,
        "the kitchen",
        "kitchen, kitchenette, rasoi, rasoighar, samayalarai, किचन, रसोई, रसोईघर, கிச்சன், கிச்சன்ல, சமையலறை, சமையலறையில்",
    ),
    (
        KITCHEN | LAUNDRY | CELLAR,
        "the pantry",
        "pantry, store room, storeroom",
    ),
    (
        KITCHEN | DINING | LIVING,
        "the dining room",
        "dining room, dining, डाइनिंग रूम, டைனிங் ரூம்",
    ),
    (
        LIVING | HALL | DINING,
        "the living room",
        "living room, livingroom, lounge, sitting room, drawing room, family room, tv room, baithak, लिविंग रूम, ड्राइंग रूम, \
         बैठक, லிவிங் ரூம், வரவேற்பறை, வரவேற்பறையில்",
    ),
    (
        LIVING | HALL | DINING,
        "the hall",
        "hall, हॉल, ஹால், ஹால்ல, ஹாலில், கூடம், கூடத்தில்",
    ),
    (
        HALL,
        "the hallway",
        "hallway, corridor, entrance, foyer, landing, staircase",
    ),
    (
        BED,
        "the bedroom",
        "bedroom, bed room, बेडरूम, शयनकक्ष, பெட்ரூம், பெட்ரூம்ல, படுக்கையறை, படுக்கையறையில்",
    ),
    (
        BED | SPARE | OFFICE,
        "the guest room",
        "guest room, spare room, guest bedroom, kids room, kids bedroom, childrens room, childrens bedroom, nursery, baby room",
    ),
    (
        BATH,
        "the bathroom",
        "bathroom, bath room, washroom, restroom, toilet, ensuite, बाथरूम, பாத்ரூம், பாத்ரூம்ல, குளியலறை, குளியலறையில்",
    ),
    (
        OFFICE | SPARE,
        "the office",
        "office, home office, study, study room, workroom, library",
    ),
    (
        OUTSIDE,
        "the garden",
        "garden, yard, backyard, lawn, terrace, balcony, patio, porch, veranda, outside, outdoors, बगीचा, बालकनी, தோட்டம், பால்கனி",
    ),
    (GARAGE, "the garage", "garage, carport, गैराज, கேரேஜ்"),
    (CELLAR, "the basement", "basement, cellar"),
    (ATTIC, "the attic", "attic, loft"),
    (
        LAUNDRY | BATH | KITCHEN,
        "the laundry room",
        "laundry room, laundry, utility room",
    ),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Room {
    means: u16,
    /// For the person and the AI
    pub called: &'static str,
    said: String,
}

impl Room {
    /// Certainly, also if it was heard slightly wrong: "bathroom" sounds like "bedroom".
    pub fn is_another(&self, other: &Room) -> bool {
        self.means & other.means == 0
            && sounds_like(&self.said, &other.said).is_none()
            && sounds_like(&other.said, &self.said).is_none()
    }
}

/// The rooms in these words, and the words that are left.
pub(super) fn split(words: &[String]) -> (Vec<Room>, Vec<Option<&str>>) {
    let mut rooms: Vec<Room> = Vec::new();
    let mut left: Vec<Option<&str>> = Vec::new();
    let mut at = 0;
    while at < words.len() {
        match longest(&words[at..]) {
            Some((length, room)) => {
                // Where the room stood, so that nobody takes the words around it for one name
                left.push(None);
                at += length;
                if !rooms.contains(&room) {
                    rooms.push(room);
                }
            }
            None => {
                left.push(Some(&words[at]));
                at += 1;
            }
        }
    }
    (rooms, left)
}

/// The rooms that a text on the screen names.
pub(super) fn named(text: &str) -> Vec<Room> {
    split(&plain_words(text)).0
}

/// The room, if the text is nothing but its name, such as the heading above its things. It can have a number.
pub(super) fn is_only(text: &str) -> Option<Room> {
    let words = plain_words(text);
    let (mut rooms, left) = split(&words);
    let is_number = |word: &str| word.chars().all(|c| c.is_ascii_digit());
    let is_nothing_else = left.iter().flatten().all(|word| is_number(word));
    rooms.pop().filter(|_| rooms.is_empty() && is_nothing_else)
}

/// The room with the most words at the beginning of these: "guest bedroom" is more than a "guest" in the "bedroom".
fn longest(words: &[String]) -> Option<(usize, Room)> {
    let begins = |name: &str| {
        let mut count = 0;
        let fits = name.split_whitespace().all(|part| {
            count += 1;
            words.get(count - 1).is_some_and(|word| word == part)
        });
        fits.then_some(count)
    };
    let all = ROOMS.iter().flat_map(|(means, called, names)| {
        let names = names.split(", ");
        names.map(move |name| (*means, *called, name.trim()))
    });
    let found = all.filter_map(|(means, called, name)| {
        let room = Room {
            means,
            called,
            said: name.into(),
        };
        Some((begins(name)?, room))
    });
    found.max_by_key(|(count, _)| *count)
}
