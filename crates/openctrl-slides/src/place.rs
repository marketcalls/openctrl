//! Puts what stands on a slide into its places, in sizes that fit. What is too long for one slide becomes several pages.

mod columns;
mod foot;
mod number;
mod picture;
mod points;
mod table;
#[cfg(test)]
mod tests;

use crate::layout::{self, FREE_IN_BOX, Layout, area};
use crate::measure::Measure;
use crate::role::{Anchor, Role};
use crate::writing::stands_higher;
use openctrl_core::editor::Area;
use openctrl_core::screen::{Signal, Trouble};
use openctrl_core::slides::look::{self, Letters};
use openctrl_core::slides::{Divided, Form, Presentation, Setting, Size, Slide, Taken};

pub use table::{Table, roles};

/// One slide of the file. All places are on the sheet of the look, and as if it were read from the left.
pub struct Page {
    pub layout: Layout,
    /// What stands on it, for whoever reads the presentation later.
    pub slide: Slide,
    pub texts: Vec<Words>,
    /// The lines below the heads of columns.
    pub lines: Vec<Area>,
    pub table: Option<Table>,
}

/// A text in its place.
#[derive(Clone, Debug)]
pub struct Words {
    pub role: Role,
    /// Which of the places for this role in the layout.
    pub nth: usize,
    pub paragraphs: Vec<String>,
    /// Where its box is. The text itself can be less high.
    pub area: Area,
    pub letters: Letters,
    /// How many times larger or smaller than usual they are.
    pub step: i32,
    /// Between two paragraphs.
    pub between: f32,
    pub height: f32,
    /// No word is so long that it goes on in the next line.
    pub keeps_words: bool,
}

/// No text that the core allows needs to be smaller, not even one of the widest letters.
const SMALLEST: i32 = -20;
/// The line below the title of the first slide can have so many lines.
const MOST_LINES_ON_FIRST: f32 = 4.0;
/// So much stays for what a slide is about, also if somebody wants a long title larger.
const LEAST_ROOM: f32 = 90.0;
/// There a larger title and the line below it have to end.
const END_OF_LARGER: f32 = layout::FOOT - 2.0 * look::AROUND_BLOCK - LEAST_ROOM;

/// So much of the usual room stays between two points where there is hardly enough.
const TIGHT: f32 = 0.5;

/// Everything that is needed to find places for texts.
pub struct Board<'a> {
    measure: &'a Measure,
    /// The name of the presentation at the bottom, for the usual slide and for the one with a picture, where there is less room.
    names: [Option<Words>; 2],
}

/// The title, the line below it, and the room that is left.
struct Top {
    texts: Vec<Words>,
    room: Area,
    /// The room below the title alone.
    room_without_under: Area,
}

impl Top {
    /// What one of the pages for the same slide has of it. The title is as large on all of them, and the line below it stands only on
    /// the first.
    fn of_page(&self, nth: usize) -> (Vec<Words>, Area) {
        if nth == 0 {
            return (self.texts.clone(), self.room);
        }
        let titles = self.texts.iter().filter(|it| it.role == Role::Title);
        (titles.cloned().collect(), self.room_without_under)
    }
}

/// All pages, and which slides became several ones.
pub fn pages(
    presentation: &Presentation,
    measure: &Measure,
    signal: &Signal,
) -> Result<(Vec<Page>, Vec<Divided>), Trouble> {
    let board = Board::new(measure, &presentation.name);
    let (mut pages, mut divided) = (Vec::new(), Vec::new());
    let last = presentation.slides.len();
    for (number, slide) in (1..).zip(&presentation.slides) {
        signal.check()?;
        let begin = pages.len() + 1;
        measure.forget();
        let mut new = board.pages(slide, number == 1 || number == last);
        let is_part = new.len() > 1 || slide.taken.is_some();
        new.iter_mut()
            .for_each(|page| page.notes_what_it_took(is_part));
        pages.extend(new);
        if pages.len() > begin {
            divided.push(Divided {
                slide: number,
                now: begin..=pages.len(),
            });
        }
    }
    Ok((pages, divided))
}

impl Page {
    /// Alone, a part of a longer slide would look different when the file is written again. All others are found again as they are.
    fn notes_what_it_took(&mut self, is_part: bool) {
        let mut titles = self.texts.iter().filter(|it| it.role == Role::Title);
        let title = titles.next().map(|it| it.step);
        let taken = self.slide.taken.take().unwrap_or_default();
        self.slide.taken = is_part.then_some(Taken { title, ..taken });
    }
}

impl Words {
    /// The text begins here. Its box is the one of the layout, unless that lies elsewhere, has too little room, or goes further down than
    /// to `next`, where something else begins. Then the box is a little higher than the text.
    fn at(self, layout: Layout, x: f32, y: f32, next: f32) -> Words {
        let height = self.height + FREE_IN_BOX;
        let is_at_bottom = self.role.anchor() == Anchor::Bottom;
        let y = if is_at_bottom { y - FREE_IN_BOX } else { y };
        let own = area(x, y, self.area.width, height);
        let is_right = |place: &Area| {
            let is_there = if is_at_bottom {
                is_close(place.bottom(), own.bottom())
            } else {
                is_close(place.y, own.y) && is_at_most(place.bottom(), next)
            };
            let is_as_wide = is_close(place.width, own.width) && is_close(place.x, own.x);
            is_there && is_as_wide && place.height >= own.height
        };
        let place = layout.place(self.role, self.nth).map(|it| it.area);
        self.within(place.filter(is_right).unwrap_or(own))
    }

    /// With only a part of the room between its paragraphs.
    fn closer(mut self) -> Words {
        let gaps = self.paragraphs.len().saturating_sub(1) as f32;
        let between = self.between * TIGHT;
        self.height -= gaps * (self.between - between);
        self.between = between;
        self
    }

    fn within(mut self, area: Area) -> Words {
        self.area = area;
        self
    }

    /// Where the text itself is.
    #[cfg(test)]
    pub fn text_area(&self) -> Area {
        let free = self.area.height - self.height;
        let above = match self.role.anchor() {
            Anchor::Top => 0.0,
            Anchor::Middle => free / 2.0,
            Anchor::Bottom => free,
        };
        let (x, y) = (self.area.x, self.area.y + above);
        area(x, y, self.area.width, self.height)
    }
}

impl<'a> Board<'a> {
    pub fn new(measure: &'a Measure, name: &str) -> Board<'a> {
        let name = |layout: Layout| {
            let [area, _] = layout.foot();
            foot::name(measure, name, area.width).map(|words| words.within(area))
        };
        Board {
            measure,
            names: [name(Layout::Points), name(Layout::Picture)],
        }
    }

    /// `is_at_an_end` for the first and the last slide of the presentation.
    fn pages(&self, slide: &Slide, is_at_an_end: bool) -> Vec<Page> {
        if slide.picture.is_some() {
            self.picture(slide)
        } else if !slide.points.is_empty() {
            self.points(slide)
        } else if !slide.columns.is_empty() {
            self.columns(slide)
        } else if let Some(number) = &slide.number {
            vec![self.number(slide, number)]
        } else if !slide.table.is_empty() {
            self.table(slide)
        } else if is_at_an_end {
            vec![self.first(slide)]
        } else {
            vec![self.page(Layout::Title, slide.clone(), self.top(slide).texts)]
        }
    }

    /// The first slide, and a last one that says as little: the title at the top, and the line at the bottom.
    fn first(&self, slide: &Slide) -> Page {
        let layout = Layout::First;
        let mut texts = Vec::new();
        let mut end = layout::FOOT + look::FOOT.line;
        let mut next = end;
        if !slide.under.is_empty() {
            let role = Role::FirstUnder;
            let most = lines_high(role, &slide.under, MOST_LINES_ON_FIRST);
            let under = shrunk(self.measure, role, &slide.under, layout::WIDTH, most);
            let under = self.wished(under, slide.text_size, most);
            let y = end - under.height;
            let under = under.at(layout, look::EDGE, y, end);
            (end, next) = (y - look::ABOVE_FIRST_UNDER, under.area.y);
            texts.push(under);
        }
        if !slide.title.is_empty() {
            let (role, width) = (Role::FirstTitle, look::TITLE_WIDTH);
            let most = end - look::EDGE;
            let title = shrunk(self.measure, role, &slide.title, width, most);
            let title = self.wished(title, slide.title_size, most);
            texts.insert(0, title.at(layout, look::EDGE, look::EDGE, next));
        }
        self.page(layout, slide.clone(), texts)
    }

    /// The title and the line below it, and the room for the rest.
    fn top(&self, slide: &Slide) -> Top {
        let layout = Layout::Points;
        if slide.under.is_empty() {
            return self.title(slide, layout, look::MOST_TITLE_LINES, 0.0);
        }
        let most = look::MOST_UNDER_LINES * look::TEXT.line;
        let under = shrunk(
            self.measure,
            Role::Under,
            &slide.under,
            layout.width(),
            most,
        );
        let below = look::ABOVE_UNDER + under.height;
        let mut top = self.title(slide, layout, look::MOST_TITLE_LINES, below);
        let y = match top.texts.last() {
            Some(title) => look::EDGE + title.height + look::ABOVE_UNDER,
            None => look::EDGE,
        };
        let under = self.wished(under, slide.text_size, END_OF_LARGER - y);
        top.room = layout::room_below(y + under.height);
        let next = top.room.y - FREE_IN_BOX;
        top.texts.push(under.at(layout, look::EDGE, y, next));
        top
    }

    /// Only the title. `below` is the room for a line that comes under it.
    fn title(&self, slide: &Slide, layout: Layout, most_lines: f32, below: f32) -> Top {
        if slide.title.is_empty() {
            let room = layout::room_below(look::EDGE - look::AROUND_BLOCK);
            return Top {
                texts: Vec::new(),
                room,
                room_without_under: room,
            };
        }
        let (width, usual) = (layout.width(), most_lines * look::TITLE.line);
        let larger = END_OF_LARGER - below - look::EDGE;
        let taken = slide.taken.as_ref().and_then(|it| it.title);
        let taken = taken.map(|step| {
            let title = [slide.title.clone()];
            set(self.measure, Role::Title, &title, step, width)
        });
        let taken = taken.filter(|it| is_at_most(it.height, usual.max(larger)));
        let title = taken.unwrap_or_else(|| {
            let title = shrunk(self.measure, Role::Title, &slide.title, width, usual);
            self.wished(title, slide.title_size, larger)
        });
        let end = look::EDGE + title.height;
        let (room, next) = (layout::room_below(end), end + look::ABOVE_UNDER);
        Top {
            texts: vec![title.at(layout, look::EDGE, look::EDGE, next)],
            room,
            room_without_under: room,
        }
    }

    /// One size larger or smaller than it would be otherwise, if it is not higher than this then.
    fn wished(&self, words: Words, wish: Size, most: f32) -> Words {
        if wish == Size::Normal {
            return words;
        }
        let (step, width) = (words.step + wish.steps(), words.area.width);
        let other = set(self.measure, words.role, &words.paragraphs, step, width);
        if is_at_most(other.height, most) {
            other
        } else {
            words
        }
    }

    /// Points in the form that the setting wants. Their box still has to find its place.
    fn list(&self, role: Role, texts: &[String], setting: Setting, width: f32) -> Words {
        let words = set(self.measure, role, texts, setting.step, width);
        if setting.form == Form::Tight {
            words.closer()
        } else {
            words
        }
    }

    fn page(&self, layout: Layout, slide: Slide, mut texts: Vec<Words>) -> Page {
        let [usual, beside_picture] = &self.names;
        let name = match layout {
            Layout::First => None,
            Layout::Picture => beside_picture.clone(),
            _ => usual.clone(),
        };
        texts.extend(name);
        Page {
            layout,
            slide,
            texts,
            lines: Vec::new(),
            table: None,
        }
    }
}

/// The texts of one place at this step. The box is only as wide as said, and still has to find its place.
fn set(measure: &Measure, role: Role, paragraphs: &[String], step: i32, width: f32) -> Words {
    let stands_higher = paragraphs.iter().any(|it| stands_higher(it));
    let (letters, between) = role.letters(stands_higher, step);
    let (face, inside) = (role.face(), width - role.indent());
    let lines = |text: &String| measure.lines(text, face, letters.size, inside);
    let lines: usize = paragraphs.iter().map(lines).sum();
    let keeps = |text: &String| measure.keeps_words(text, face, letters.size, inside);
    let gaps = paragraphs.len().saturating_sub(1);
    Words {
        role,
        nth: 0,
        paragraphs: paragraphs.to_vec(),
        area: area(0.0, 0.0, width, 0.0),
        letters,
        step,
        between,
        height: lines as f32 * letters.line + gaps as f32 * between,
        keeps_words: paragraphs.iter().all(keeps),
    }
}

/// A text that cannot go on anywhere else. It becomes as small as it has to, so that it is not higher than this. For a word that is too
/// long it does not become smaller than one can read well.
fn shrunk(measure: &Measure, role: Role, text: &str, width: f32, most: f32) -> Words {
    let paragraphs = [text.to_owned()];
    let at = |step| set(measure, role, &paragraphs, step, width);
    let fits = |words: &Words| is_at_most(words.height, most);
    let mut close = (-look::STEPS_TO_KEEP_WORDS..=0).rev().map(at);
    let whole = close.find(|words| words.keeps_words && fits(words));
    whole
        .or_else(|| (SMALLEST..=0).rev().map(at).find(fits))
        .unwrap_or_else(|| at(SMALLEST))
}

/// So many lines of this text in its usual size.
fn lines_high(role: Role, text: &str, lines: f32) -> f32 {
    lines * role.letters(stands_higher(text), 0).0.line
}

/// Sums of parts are never exact.
fn is_at_most(height: f32, most: f32) -> bool {
    height <= most + 0.01
}

fn is_close(one: f32, other: f32) -> bool {
    (one - other).abs() < 0.01
}

/// One of the pages for a slide that is too long. What belongs only once stays on the first one.
fn part(slide: &Slide, nth: usize, setting: Setting) -> Slide {
    let mut slide = slide.clone();
    slide.taken = Some(Taken {
        text: Some(setting),
        ..Taken::default()
    });
    if nth > 0 {
        slide.under.clear();
        slide.notes.clear();
    }
    slide
}
