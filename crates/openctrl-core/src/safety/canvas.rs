//! What an app paints itself: a sheet to draw on, a board, a timeline. No list of controls says what is there, so the words of the
//! person and what was recognized in the picture have to.

use super::Told;
use super::names::read;
use super::refused::REFUSALS;
use crate::address::Address;

/// What a person wants on such an area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Canvas {
    /// The words on it belong to the drawing.
    Drawing,
    /// The words on it can be buttons.
    Game,
}

/// Where the person lets openctrl draw, play or click on what an app paints itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Painted {
    /// By host, or by id for an app.
    pub place: String,
    /// What they asked for. Nothing if they only said yes to a click or a line there.
    pub canvas: Option<Canvas>,
}

/// What the computer recognized in the picture around the point of a click, or where a line begins and ends.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Written {
    /// On the point or directly beside it. Every line and every button by itself.
    pub there: Vec<String>,
    /// If nothing stands there, the next text in the same row. A button can be much wider than its words.
    pub near: Vec<String>,
    /// Further away in the same row.
    pub beside: Vec<String>,
    /// Close above it, as the question of a painted window stands above its buttons.
    pub above: Vec<String>,
    /// Everywhere else in the window.
    pub elsewhere: Vec<String>,
}

impl Written {
    /// What stands at another point as well.
    pub(crate) fn and(mut self, more: Written) -> Written {
        let add = |all: &mut Vec<String>, more: Vec<String>| {
            for text in more {
                if !all.contains(&text) {
                    all.push(text);
                }
            }
        };
        add(&mut self.there, more.there);
        add(&mut self.near, more.near);
        add(&mut self.beside, more.beside);
        add(&mut self.above, more.above);
        add(&mut self.elsewhere, more.elsewhere);
        self
    }
}

const BREAK: &str = ",";

impl Canvas {
    /// What this asks for: "draw a cat without a tail", "make a diagram of a shop" and "play a game of chess", but not "do not
    /// draw", and not "send the drawing to Sam".
    pub(crate) fn wanted_in(text: &str) -> Option<Canvas> {
        /// So many words before it can turn it around: "I do not want you to draw".
        const NEAR: usize = 5;
        let words = words_of(text);
        let is_meant = |at: usize| {
            let before = &words[at.saturating_sub(NEAR)..at];
            !before.iter().any(|word| REFUSALS.contains(&word.as_str()))
        };
        let mut all = 0..words.len();
        if all.clone().any(|at| plays(&words, at) && is_meant(at)) {
            return Some(Canvas::Game);
        }
        all.any(|at| draws(&words, at) && is_meant(at))
            .then_some(Canvas::Drawing)
    }
}

/// Without addresses, because "draw.example.com" asks for nothing. Where a sentence or a part of it ends, there is a break.
fn words_of(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    for part in text.split_whitespace() {
        let ends = part.ends_with([',', '.', '!', '?', ';', ':']);
        let bare = part.trim_end_matches([',', '.', '!', '?', ';', ':']);
        match bare.contains('.') && Address::read(bare).is_some_and(|read| read.is_ok()) {
            true => words.push("site".into()),
            false => words.extend(read(bare).words),
        }
        if ends {
            words.push(BREAK.into());
        }
    }
    for at in 1..words.len() {
        // "Go on with the drawing", but not "click on the drawing".
        if words[at] == "on" && is_in("go carry keep work", &words[at - 1]) {
            words[at] = "continue".into();
        }
    }
    words
}

fn is_in(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|it| it == word)
}

fn plays(words: &[String], at: usize) -> bool {
    const NEAR: usize = 5;
    /// Only after "play": "delete the game" is something else.
    const GAMES: &str = "game games chess checkers draughts sudoku solitaire minesweeper tac puzzle crossword cards rummy ludo \
                         carrom";
    /// "Solve this problem" is something else.
    const PUZZLES: &str = "puzzle sudoku crossword";
    let after = &words[at + 1..words.len().min(at + 1 + NEAR)];
    let about = |list: &str| after.iter().any(|word| is_in(list, word));
    words[at] == "play" && about(GAMES) || words[at] == "solve" && about(PUZZLES)
}

/// Whether the word at this place asks for a drawing. What is only said about one does not count: it switches off that openctrl
/// looks at the words on what it clicks.
fn draws(words: &[String], at: usize) -> bool {
    /// Then somebody else is to draw, or a page about it is to be found.
    const TELLS: &str =
        "tell ask remind message text email mail send forward share search google find look type";
    let word = words[at].as_str();
    let starts = |at: &usize| *at == 0 || is_in(", and then", &words[at - 1]);
    let start = (0..=at).rev().find(starts).unwrap_or(0);
    let before = &words[start..at];
    if before.iter().any(|word| is_in(TELLS, word)) {
        return false;
    }
    let next = words.get(at + 1).map_or("", String::as_str);
    match word {
        "draw" => is_verb(before, next),
        "sketch" | "paint" | "doodle" | "scribble" | "diagram" | "flowchart"
            if begins(before, next, word) =>
        {
            true
        }
        "drawing" | "sketching" | "painting"
            if before
                .last()
                .is_some_and(|last| is_in("start begin keep continue", last)) =>
        {
            true
        }
        "chart" => before.last().is_some_and(|last| last == "flow") && is_worked_on(before, next),
        _ => {
            const THINGS: &str = "drawing drawings sketch sketches painting paintings doodle diagram diagrams flowchart \
                                  flowcharts whiteboard";
            is_in(THINGS, word) && is_worked_on(before, next)
        }
    }
}

const POINTS: &str = "the a an this that my your our his her their its";
/// "The drawing app" and "the diagram folder" are no drawings.
const NAMED_AFTER: &str = "app apps application program software tool tools site website page folder file files group class \
                           channel contest lesson video tutorial book room";

/// "Draw" is nearly always an order, also in the middle of words in another language. "The lucky draw" is none.
fn is_verb(before: &[String], next: &str) -> bool {
    let mut near = before.iter().rev().take(2);
    let mut last = before.iter().rev().take(1);
    !near.any(|word| is_in(POINTS, word) || is_in("lucky prize", word))
        && !last.any(|word| is_in("open close launch install called named", word))
        && !is_in(NAMED_AFTER, next)
}

/// Whether an order can begin here. "Sketch" and "paint" are as often a thing or an app.
fn begins(before: &[String], next: &str, word: &str) -> bool {
    const LEADS: &str = "please now also just to you me lets us kindly again ok okay hey first next so or quickly simply start";
    let Some(last) = before.last() else {
        return !is_in(NAMED_AFTER, next);
    };
    // "Go to paint" and "copy it to paint" mean the app.
    let names_the_app = word == "paint" && last == "to" && !is_in(POINTS, next) && next != "it";
    is_in(LEADS, last) && !names_the_app && !is_in(NAMED_AFTER, next)
}

/// Whether the thing after these words is to be made or changed, and nothing else is to be done with it.
fn is_worked_on(before: &[String], next: &str) -> bool {
    const MAKES: &str = "make create build design generate prepare produce do compose construct";
    const CHANGES: &str =
        "change edit update correct fix improve extend finish complete continue redo resume";
    const WORKS_IN_IT: &str = "add put insert place write move connect link delete remove rename resize colour color join";
    const WANTS: &str = "want need give like";
    const NEW: &str = "a an some another new one two three";
    /// "A copy of the drawing" and "a mail about the drawing" are something else.
    const ABOUT: &str = "of from for about to who that which";
    if is_in(NAMED_AFTER, next) {
        return false;
    }
    let after = |list: &str| {
        let at = before.iter().rposition(|word| is_in(list, word))?;
        Some(&before[at + 1..])
    };
    let has = |words: &[String], list: &str| words.iter().any(|word| is_in(list, word));
    let is_direct = |words: &[String]| !has(words, ABOUT);
    let points = before
        .iter()
        .rev()
        .take_while(|word| is_in(POINTS, word))
        .count();
    let is_inside = before[..before.len() - points]
        .last()
        .is_some_and(|word| is_in("in on into onto to inside", word));
    let works = [MAKES, CHANGES, WORKS_IN_IT];
    after(MAKES).is_some_and(|between| is_direct(between) && !has(between, "with"))
        || after(CHANGES).is_some_and(is_direct)
        || after(WANTS).is_some_and(|between| is_direct(between) && has(between, NEW))
        || is_inside && works.iter().any(|list| after(list).is_some())
}

impl Told {
    /// Whether the person wants a drawing or a game with this command.
    pub(crate) fn canvas(&self) -> Option<Canvas> {
        let wanted = |text: &Option<String>| text.as_deref().and_then(Canvas::wanted_in);
        let said = wanted(&self.words);
        let meant = || self.words.as_ref().and_then(|_| wanted(&self.english));
        said.or_else(meant).or(self.canvas)
    }

    /// "Draw a house and send it to Sam", or after a drawing "now delete this page". In "a shop with buy orders" it is no order.
    pub(crate) fn wants_more_than_a_drawing(&self) -> bool {
        const ORDERS: &str =
            "send share delete erase buy pay publish submit post mail email upload";
        const BEFORE: &str = "and then now please just to also";
        let mut texts = [&self.words, &self.english].into_iter().flatten();
        texts.any(|text| {
            let words = words_of(text);
            let begins = |at: usize| {
                let before = at.checked_sub(1).map(|at| &words[at]);
                before.is_none_or(|before| before == BREAK || is_in(BEFORE, before))
            };
            (0..words.len()).any(|at| is_in(ORDERS, &words[at]) && begins(at))
        })
    }

    /// The same in this place, where a command directly before this one may have asked for it.
    pub(crate) fn canvas_in(&self, place: Option<&str>) -> Option<Canvas> {
        self.canvas().or_else(|| self.painted_in(place)?.canvas)
    }

    pub(crate) fn painted_in(&self, place: Option<&str>) -> Option<&Painted> {
        let place = place?;
        self.painted.iter().find(|painted| painted.place == place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drawing_that_is_asked_for_is_understood() {
        for words in [
            "draw a cat without a tail",
            "Sketch a cat",
            "please paint a tree",
            "open the drawing site and paint a tree",
            "open paint and draw a house",
            "can you draw a house with a red roof",
            "use the pen to draw a line",
            "go to paint. Paint the sky blue",
            "ek ghar draw karo",
            "in draw.example.com draw a box",
            "go on drawing",
            "keep painting",
            "make a diagram of a shop",
            "create a detailed architecture diagram for a trading system",
            "make me a flow chart, please",
            "I want an architecture diagram",
            "finish the drawing",
            "go on with the flowchart",
            "add a box to the diagram",
            "change the color of the roof in the drawing",
            "write Start on the whiteboard",
            "diagram the login",
        ] {
            assert_eq!(Canvas::wanted_in(words), Some(Canvas::Drawing), "{words}");
        }
    }

    /// Whoever only speaks of a drawing has not said that everything on the screen belongs to one.
    #[test]
    fn a_drawing_that_is_only_spoken_of_asks_for_none() {
        for words in [
            "send the drawing to Sam",
            "give me the drawing",
            "I need the diagram for the meeting",
            "make a page with the diagram",
            "open the drawing",
            "close the sketch",
            "print the diagram",
            "delete the flowchart",
            "make a copy of the drawing",
            "create a mail with the drawing",
            "add the drawing to the mail",
            "put the file into the drawing folder",
            "open draw.example.com",
            "go to draw.example.com",
            "go to paint",
            "copy the text to paint",
            "open the drawing app",
            "join the lucky draw",
            "tell Sam to draw a cat",
            "tell Sam to finish the drawing",
            "search how to draw a cat",
            "find a diagram of the heart",
            "buy the painting",
            "sign the drawing",
            "click on the drawing",
            "do not draw anything",
            "I do not want you to draw",
        ] {
            assert_eq!(Canvas::wanted_in(words), None, "{words}");
        }
    }

    #[test]
    fn a_game_is_one_only_after_play() {
        for (words, wanted) in [
            ("play chess with me", Some(Canvas::Game)),
            ("play a round of tic tac toe", Some(Canvas::Game)),
            ("delete the game", None),
            ("do not play the game", None),
            ("play some music", None),
        ] {
            assert_eq!(Canvas::wanted_in(words), wanted, "{words}");
        }
    }
}
