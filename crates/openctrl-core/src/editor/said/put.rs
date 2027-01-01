//! New marks: "put a red arrow on Save", "write click here next to it", "hide the mail address", "number From, To and Book".

mod nouns;
mod verbs;

use super::looks::{About, Look, compares, look};
use super::open::written;
use super::phrase::Phrase;
use super::place::{self, Wanted};
use super::words::Mark;
use crate::editor::{At, Cover, Order, Setting, Tool, Which};

pub(super) fn read(p: Phrase) -> Option<Vec<Order>> {
    verbs::read(p).or_else(|| nouns::read(p))
}

/// What is said behind the tool: how it looks, where it goes, and which words it has.
#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Looks(Vec<Look>),
    At(At),
    Words(String),
}

/// What may still come.
#[derive(Clone, Copy)]
struct State {
    tool: Tool,
    wanted: Wanted,
    has_place: bool,
    has_words: bool,
    behind: Behind,
}

/// What stands before the next words. Behind a name or a text, "red" can be a part of it, but "in red" and "a little bigger" cannot.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Behind {
    Known,
    Name,
    Text,
}

impl State {
    fn new(tool: Tool) -> State {
        State {
            tool,
            wanted: Wanted::SEVERAL,
            has_place: false,
            // What cannot have any words has all that it needs.
            has_words: ![Tool::Text, Tool::Bubble].contains(&tool),
            behind: Behind::Known,
        }
    }

    fn with_place(self) -> State {
        State {
            has_place: true,
            behind: Behind::Name,
            ..self
        }
    }

    fn with_words(self) -> State {
        State {
            has_words: true,
            behind: Behind::Text,
            ..self
        }
    }
}

const SAYS: &str = "that says|which says|saying|says|that reads|reading|with the words|with the text|with the word|\
    with the title|and write|and write in it|and write on it|called|labeled|labelled|with the label|that tells|\
    with a text that says";

/// Everything up to the end of the order. Nothing if a word of it is not understood.
fn tail(p: Phrase, state: State) -> Option<Vec<Piece>> {
    if p.is_over() {
        return Some(Vec::new());
    }
    let with = |piece: Piece, rest: Vec<Piece>| {
        let mut all = vec![piece];
        all.extend(rest);
        Some(all)
    };
    if let Some((looks, rest)) = with_a_look(p, state) {
        return with(Piece::Looks(looks), rest);
    }
    let mut p = p;
    p.skip_and();
    if !state.has_place {
        let next = state.with_place();
        let mut behind = p;
        let found = place::at(&mut behind, state.wanted, &|rest| {
            tail(rest, next).is_some()
        });
        if let Some(at) = found {
            return with(Piece::At(at), tail(behind, next)?);
        }
    }
    if !state.has_words && p.eat(SAYS) {
        let next = state.with_words();
        let words = written(&mut p, &|rest| tail(rest, next).is_some())?;
        return with(Piece::Words(words.into()), tail(p, next)?);
    }
    None
}

fn with_a_look(mut p: Phrase, state: State) -> Option<(Vec<Look>, Vec<Piece>)> {
    let has_comma = p.at > 0 && p.mark_before() != Mark::Nothing;
    p.skip_and();
    let begin = p.at;
    p.skip("make it");
    if state.behind != Behind::Text {
        p.skip("but|thats|that is|which is|its");
    }
    let introduced = p.begins("by").then_some(p);
    let is_introduced = p.eat("in|with|using|as|by") || p.begins("without|not");
    let is_free = state.behind == Behind::Known || is_introduced || has_comma || p.at > begin;
    if !is_free && !compares(p) {
        return None;
    }
    let looks = look(&mut p, &mut About::tool(state.tool)).or_else(|| {
        // "By 3" is one of the looks, and not a 3.
        p = introduced?;
        look(&mut p, &mut About::tool(state.tool))
    })?;
    let next = State {
        behind: Behind::Known,
        ..state
    };
    Some((looks, tail(p, next)?))
}

/// The orders for a new mark, from what was said about it. `first` is what makes it this kind of mark.
fn orders(tool: Tool, first: Vec<Setting>, at: Option<At>, pieces: Vec<Piece>) -> Vec<Order> {
    let mut settings = first;
    let mut at = at;
    let mut bigger = Vec::new();
    for piece in pieces {
        let looks = match piece {
            Piece::At(found) => {
                at = Some(found);
                continue;
            }
            Piece::Words(words) => vec![Look::Is(Setting::Words(words))],
            Piece::Looks(looks) => looks,
        };
        for look in looks {
            match look {
                Look::Is(cover @ Setting::Cover(_)) => replace_cover(&mut settings, cover),
                Look::Is(setting) => settings.push(setting),
                Look::Big(amount) => bigger.push(Order::Resize(Which::Chosen, amount)),
            }
        }
    }
    let at = at.unwrap_or(At::Free);
    let mut orders = vec![Order::Put { tool, settings, at }];
    orders.extend(bigger);
    orders
}

/// "Hide it with squares" does not black it out first.
fn replace_cover(settings: &mut Vec<Setting>, cover: Setting) {
    settings.retain(|it| !matches!(it, Setting::Cover(_)));
    settings.insert(0, cover);
}

/// Hides it so that nobody can undo it, if nothing else was asked for. Said each time, so an earlier blur does not stay by mistake.
const BLACK: Setting = Setting::Cover(Cover::BlackOut);
