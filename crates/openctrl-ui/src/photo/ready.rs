//! Styles to take with one press. Each is a list of settings, so a press gives the same order that a sentence gives.

use crate::photo::art::{
    self, Art, Layer, Paper, arrow, bubble, fill, letter, line, on_screen, outline, words_in,
};
use crate::photo::host::OwnPicture;
use gpui::rgb;
use openctrl_core::editor::{
    Across, Amount, BubbleForm, Color, Count, Cover, Dashes, EdgeForm, Form, Setting,
    ShadowSetting, Symbol, Tip, Tool,
};
use openctrl_picture::Style;

pub const GRAY: Color = Color(0xb8, 0xaf, 0xbd);
pub const YELLOW: Color = Color(0xff, 0xe1, 0x4d);
const SLATE: Color = Color(0x5c, 0x7f, 0x9c);

#[derive(Clone, Debug, PartialEq)]
pub struct Ready {
    /// What a screen reader says, and what the person can say.
    pub name: String,
    pub settings: Vec<Setting>,
    pub art: Art,
}

fn ready(name: impl Into<String>, settings: Vec<Setting>, art: Art) -> Ready {
    Ready {
        name: name.into(),
        settings,
        art,
    }
}

/// Nothing for a tool that has none.
pub fn styles(tool: Tool, paper: &Paper) -> Vec<Ready> {
    match tool {
        Tool::Arrow => arrows(paper),
        Tool::Line => lines(paper),
        Tool::Pen => pens(paper),
        Tool::Marker => markers(),
        Tool::Shape => shapes(paper),
        Tool::Text => texts(paper),
        Tool::Bubble => bubbles(paper),
        Tool::Steps => steps(),
        Tool::Magnify => magnifiers(),
        Tool::Hide => covers(paper),
        Tool::Simplify => bars(paper),
        Tool::Fill => fills(paper),
        Tool::Eraser => erasers(paper),
        _ => Vec::new(),
    }
}

/// The one that looks like this style. The width of a line may differ, and then the nearest one counts.
pub fn chosen(all: &[Ready], style: &Style) -> Option<usize> {
    let width = |ready: &Ready| {
        ready.settings.iter().find_map(|setting| match setting {
            Setting::Width(Amount::To(width)) => Some(*width),
            _ => None,
        })
    };
    let differs = |ready: &Ready| (width(ready).unwrap_or(style.width) - style.width).abs();
    let fits = |ready: &Ready| {
        let others = ready
            .settings
            .iter()
            .filter(|it| !matches!(it, Setting::Width(_)));
        let mut others = others.peekable();
        (others.peek().is_some() || width(ready).is_some()) && others.all(|it| has(style, it))
    };
    let fitting = all.iter().enumerate().filter(|(_, ready)| fits(ready));
    fitting
        .min_by(|(_, one), (_, other)| differs(one).total_cmp(&differs(other)))
        .map(|(number, _)| number)
}

/// Whether a style has this already. Only for what the ready ones set.
fn has(style: &Style, setting: &Setting) -> bool {
    let near = |one: f32, other: f32| (one - other).abs() < 0.01;
    match setting {
        Setting::Color(color) => style.color == *color,
        Setting::Inside(color) => style.inside == *color,
        Setting::Edge(color) => style.edge == *color,
        Setting::NumberColor(color) => style.number_color == *color,
        Setting::Line(line) => style.line == *line,
        Setting::Start(tip) => style.start == *tip,
        Setting::End(tip) => style.end == *tip,
        Setting::Curved(curved) => style.curved == *curved,
        Setting::Form(form) => style.form == *form,
        Setting::Bubble(form) => style.bubble == *form,
        Setting::Count(count) => style.count == *count,
        Setting::Cover(cover) => style.cover == *cover,
        Setting::Symbol(symbol) => style.symbol == *symbol,
        Setting::Strength(Amount::To(strength)) => near(style.strength, *strength),
        Setting::ColorsFromPicture(on) => style.colors_from_picture == *on,
        Setting::PicturesToo(on) => style.pictures_too == *on,
        _ => true,
    }
}

const PLAIN: [(&str, Color); 5] = [
    ("Red", Color::RED),
    ("Amber", Color::AMBER),
    ("Green", Color::GREEN),
    ("Blue", Color::BLUE),
    ("Ink", Color::INK),
];

fn arrows(paper: &Paper) -> Vec<Ready> {
    use Dashes::{Dashes as Long, Dots, Full};
    let one = |name: &str, color, width: f32, (gaps, both, curved): (Dashes, bool, bool)| {
        let settings = vec![
            Setting::Color(color),
            Setting::Width(Amount::To(width)),
            Setting::Line(gaps),
            Setting::Start(if both { Tip::Head } else { Tip::Plain }),
            Setting::End(Tip::Head),
            Setting::Curved(curved),
        ];
        let drawn = match width {
            THIN => 1.8,
            WIDE => 5.5,
            _ => 3.0,
        };
        let art = arrow(paper.of(color), drawn, gaps_of(gaps), both, curved);
        ready(name, settings, art)
    };
    let plain = PLAIN.map(|(name, color)| one(name, color, USUAL, (Full, false, false)));
    let others = [
        ("Red, curved", Color::RED, USUAL, (Full, false, true)),
        ("Red, dots", Color::RED, USUAL, (Dots, false, false)),
        ("Blue, dashes", Color::BLUE, USUAL, (Long, false, false)),
        ("Green, both ends", Color::GREEN, USUAL, (Full, true, false)),
        ("Ink, thin", Color::INK, THIN, (Full, false, false)),
        ("Red, wide", Color::RED, WIDE, (Full, false, false)),
        ("Blue, curved", Color::BLUE, USUAL, (Full, false, true)),
    ];
    let others = others.map(|(name, color, width, form)| one(name, color, width, form));
    plain.into_iter().chain(others).collect()
}

/// In points.
const THIN: f32 = 2.0;
const USUAL: f32 = 4.0;
const WIDE: f32 = 12.0;

fn gaps_of(line: Dashes) -> &'static str {
    match line {
        Dashes::Full => "",
        Dashes::Dashes => "7 6",
        Dashes::Dots => "1 6",
    }
}

fn lines(paper: &Paper) -> Vec<Ready> {
    use Dashes::{Dashes as Long, Dots, Full};
    const UP: &str = "M9 31L31 9";
    const FLAT: &str = "M8 20H32";
    const WAVE: &str = "M8 28C14 6 26 34 32 12";
    let one = |name: &str, color, (width, drawn): (f32, f32), gaps, path: &'static str| {
        let settings = vec![
            Setting::Color(color),
            Setting::Width(Amount::To(width)),
            Setting::Line(gaps),
            Setting::Curved(path == WAVE),
        ];
        let art = vec![line(path, paper.of(color), drawn).with_gaps(gaps_of(gaps))];
        ready(name, settings, art)
    };
    let usual = (USUAL, 3.0);
    let plain = PLAIN.map(|(name, color)| one(name, color, usual, Full, UP));
    let others = [
        one("Red, wide", Color::RED, (WIDE, 6.0), Full, UP),
        one("Red, dots", Color::RED, usual, Dots, UP),
        one("Blue, dashes", Color::BLUE, usual, Long, UP),
        one("Green, curved", Color::GREEN, usual, Full, WAVE),
        one("Ink, thin", Color::INK, (THIN, 1.6), Full, FLAT),
        one("Amber, wide", Color::AMBER, (WIDE, 8.0), Full, FLAT),
        one("Blue, curved dashes", Color::BLUE, usual, Long, WAVE),
    ];
    plain.into_iter().chain(others).collect()
}

fn pens(paper: &Paper) -> Vec<Ready> {
    let one = |name: &str, color, width, drawn| {
        let path = "M8 27C11 10 18 8 18 17C18 26 13 31 20 30C27 29 25 17 32 15";
        let settings = vec![Setting::Color(color), Setting::Width(Amount::To(width))];
        ready(name, settings, vec![line(path, paper.of(color), drawn)])
    };
    let plain = PLAIN.map(|(name, color)| one(name, color, USUAL, 3.0));
    let wide = one("Red, wide", Color::RED, WIDE, 6.0);
    plain.into_iter().chain([wide]).collect()
}

fn markers() -> Vec<Ready> {
    let colors = [
        ("Yellow", YELLOW),
        ("Green", Color(0x8e, 0xe6, 0xa8)),
        ("Blue", Color(0x8c, 0xc8, 0xff)),
        ("Pink", Color(0xff, 0x9f, 0xc0)),
        ("Orange", Color(0xff, 0xc2, 0x7a)),
        ("Violet", Color(0xd5, 0xb5, 0xff)),
    ];
    colors
        .map(|(name, color)| {
            let art = vec![
                fill("M5 13H35V27H5Z", on_screen(color)),
                line("M9 20H31", on_screen(Color::INK), 2.4),
            ];
            ready(name, vec![Setting::Color(color)], art)
        })
        .into()
}

fn shapes(paper: &Paper) -> Vec<Ready> {
    use Dashes::{Dashes as Long, Full};
    let one = |name: &str, form, inside: Option<Color>, edge: Option<Color>, gaps| {
        let settings = vec![
            Setting::Form(form),
            Setting::Inside(inside),
            Setting::Edge(edge),
            Setting::Line(gaps),
        ];
        let path = outline(form);
        let width = if edge == Some(Color::INK) { 2.4 } else { 3.0 };
        let gaps = if gaps == Long { "5 5" } else { "" };
        let inside = inside.map(|color| fill(path, paper.of(color)));
        let edge = edge.map(|color| line(path, paper.of(color), width).with_gaps(gaps));
        ready(name, settings, inside.into_iter().chain(edge).collect())
    };
    let (red, blue, green) = (Some(Color::RED), Some(Color::BLUE), Some(Color::GREEN));
    let (amber, ink) = (Some(Color::AMBER), Some(Color::INK));
    vec![
        one("Red box", Form::Box, None, red, Full),
        one("Red circle", Form::Circle, None, red, Full),
        one("Full blue box", Form::Box, blue, None, Full),
        one("Green rounded box", Form::RoundedBox, None, green, Full),
        one("Amber triangle", Form::Triangle, None, amber, Full),
        one("Ink star", Form::Star, None, ink, Full),
        one("Full amber circle", Form::Circle, amber, None, Full),
        one("Blue hexagon", Form::Hexagon, None, blue, Full),
        one("Green diamond", Form::Diamond, None, green, Full),
        one("Ink box with dashes", Form::Box, None, ink, Long),
        one("Full red star", Form::Star, red, None, Full),
        one("White box", Form::Box, Some(Color::WHITE), ink, Full),
    ]
}

fn texts(paper: &Paper) -> Vec<Ready> {
    let one = |name: &str, color, edge: Option<Color>, ground: Option<Color>| {
        let settings = vec![
            Setting::Color(color),
            Setting::Edge(edge),
            Setting::Inside(ground),
        ];
        // On a ground of its own, ink stays as dark as it will be.
        let drawn = match ground {
            Some(_) => on_screen(color),
            None => paper.of(color),
        };
        let ground = ground.map(|color| art::square(on_screen(color)));
        let letter = letter(drawn, edge.map(on_screen));
        ready(name, settings, ground.into_iter().chain(letter).collect())
    };
    let (white, ink) = (Color::WHITE, Color::INK);
    vec![
        one("Red", Color::RED, None, None),
        one("Amber with an ink edge", Color::AMBER, Some(ink), None),
        one("Green", Color::GREEN, None, None),
        one("Blue", Color::BLUE, None, None),
        one("Ink", ink, None, None),
        one("White with a red edge", white, Some(Color::RED), None),
        one("White with an ink edge", white, Some(ink), None),
        one("White on red", white, None, Some(Color::RED)),
        one("Ink on yellow", ink, None, Some(YELLOW)),
        one("White on ink", white, None, Some(ink)),
        one("Gray", GRAY, None, None),
        one("White with a blue edge", white, Some(Color::BLUE), None),
    ]
}

fn bubbles(paper: &Paper) -> Vec<Ready> {
    use BubbleForm::{ArrowBox, Box, Callout, Note, Rounded, Thought};
    let settings = |form, inside, edge, words| {
        vec![
            Setting::Bubble(form),
            Setting::Inside(inside),
            Setting::Edge(edge),
            Setting::Color(words),
        ]
    };
    let full = |name: &str, form, inside: Color, words: Color| {
        let art = vec![
            fill(bubble(form), paper.of(inside)),
            words_in(form, on_screen(words)),
        ];
        ready(name, settings(form, Some(inside), None, words), art)
    };
    let open = |name: &str, form, edge: Color, width| {
        let art = vec![line(bubble(form), paper.of(edge), width)];
        let inside = Some(Color::WHITE);
        ready(name, settings(form, inside, Some(edge), Color::INK), art)
    };
    let (white, ink) = (Color::WHITE, Color::INK);
    vec![
        full("Red box", Box, Color::RED, white),
        full("Blue box", Box, Color::BLUE, white),
        full("Green, rounded", Rounded, Color::GREEN, white),
        full("Amber, rounded", Rounded, Color::AMBER, ink),
        full("Red arrow", ArrowBox, Color::RED, white),
        full("Gray thought", Thought, GRAY, white),
        open("Box with a red edge", Box, Color::RED, 3.0),
        open("Rounded with a blue edge", Rounded, Color::BLUE, 3.0),
        open("Arrow with a green edge", ArrowBox, Color::GREEN, 3.0),
        open("Box with a line", Callout, ink, 3.0),
        full("Yellow note", Note, YELLOW, ink),
        open("Thought with an ink edge", Thought, ink, 2.4),
    ]
}

fn steps() -> Vec<Ready> {
    let one = |name: &str, form, count, ground: Color, number: Color| {
        let settings = vec![
            Setting::Color(ground),
            Setting::NumberColor(number),
            Setting::Form(form),
            Setting::Count(count),
        ];
        let edge = (ground == Color::WHITE).then(|| line(outline(form), on_screen(number), 3.0));
        let letter = count != Count::Numbers;
        let art: Art = [art::step_ground(form, on_screen(ground))]
            .into_iter()
            .chain(edge)
            .chain([art::count(letter, on_screen(number))])
            .collect();
        ready(name, settings, art)
    };
    use Count::{Capitals, Numbers};
    use Form::{Box, Circle, Drop};
    let (white, ink) = (Color::WHITE, Color::INK);
    vec![
        one("Red", Circle, Numbers, Color::RED, white),
        one("Amber", Circle, Numbers, Color::AMBER, ink),
        one("Green", Circle, Numbers, Color::GREEN, white),
        one("Blue", Circle, Numbers, Color::BLUE, white),
        one("Ink", Circle, Numbers, ink, white),
        one("Red drop", Drop, Numbers, Color::RED, white),
        one("Blue drop", Drop, Numbers, Color::BLUE, white),
        one("Green box", Box, Numbers, Color::GREEN, white),
        one("White with red", Circle, Numbers, white, Color::RED),
        one("Red with letters", Circle, Capitals, Color::RED, white),
        one("Blue box with letters", Box, Capitals, Color::BLUE, white),
        one("White with letters", Circle, Capitals, white, ink),
    ]
}

fn magnifiers() -> Vec<Ready> {
    Color::OFFERED
        .iter()
        .zip(["Red", "Amber", "Green", "Blue", "Ink", "White"])
        .map(|(color, name)| {
            let art = art::magnifier(on_screen(*color));
            ready(name, vec![Setting::Edge(Some(*color))], art)
        })
        .collect()
}

fn covers(paper: &Paper) -> Vec<Ready> {
    let bar = |color| fill("M5 14H35V26H5Z", color);
    let words = line("M8 12H32M8 20H32M8 28H24", paper.gray, 3.0);
    let strong = |strength| Setting::Strength(Amount::To(strength));
    let (blur, squares) = (Setting::Cover(Cover::Blur), Setting::Cover(Cover::Squares));
    let black = |color| vec![Setting::Cover(Cover::BlackOut), Setting::Color(color)];
    vec![
        ready(
            "Black out",
            black(Color::INK),
            vec![words, bar(on_screen(Color::INK))],
        ),
        ready("Gray out", black(GRAY), vec![bar(paper.gray)]),
        ready(
            "A little blur",
            vec![blur.clone(), strong(25.0)],
            art::blur(4, paper.ink),
        ),
        ready(
            "Much blur",
            vec![blur, strong(75.0)],
            art::blur(8, paper.ink),
        ),
        ready(
            "Small squares",
            vec![squares.clone(), strong(25.0)],
            vec![art::squares(4, paper.ink)],
        ),
        ready(
            "Large squares",
            vec![squares, strong(75.0)],
            vec![art::squares(8, paper.ink)],
        ),
    ]
}

fn bars(paper: &Paper) -> Vec<Ready> {
    let one = |name: &str, form, pictures, color: Option<Color>, art: Art| {
        let mut settings = vec![
            Setting::Form(form),
            Setting::PicturesToo(pictures),
            Setting::ColorsFromPicture(color.is_none()),
        ];
        settings.extend(color.map(Setting::Color));
        ready(name, settings, art)
    };
    let words = "M8 11H32V15H8ZM8 18.5H32V22.5H8ZM8 26H24V30H8Z";
    let (gray, blue) = (paper.gray, on_screen(Color::BLUE));
    let hills: Art = vec![
        fill("M5 11H35V29H5Z", gray).faint(0.4),
        line("M10 29L18 20L23 25L28 18L34 25", gray, 2.4),
    ];
    let full = |form| -> Layer { fill(outline(form), gray) };
    vec![
        one(
            "Gray bars",
            Form::Box,
            false,
            Some(GRAY),
            vec![fill(words, gray)],
        ),
        one(
            "Blue bars",
            Form::Box,
            false,
            Some(Color::BLUE),
            vec![fill(words, blue)],
        ),
        one(
            "Gray boxes for pictures",
            Form::Box,
            true,
            Some(GRAY),
            vec![full(Form::Box)],
        ),
        one(
            "Gray circles for pictures",
            Form::Circle,
            true,
            Some(GRAY),
            vec![full(Form::Circle)],
        ),
        one(
            "Blue-gray boxes for pictures",
            Form::Box,
            true,
            Some(SLATE),
            vec![art::square(on_screen(SLATE))],
        ),
        one("Colors from the picture", Form::Box, true, None, hills),
    ]
}

fn fills(paper: &Paper) -> Vec<Ready> {
    const FULL: &str = "M9 9H31V31H9Z";
    Color::OFFERED
        .iter()
        .zip(["Red", "Amber", "Green", "Blue", "Ink", "White"])
        .map(|(color, name)| {
            let mut art = vec![fill(FULL, on_screen(*color))];
            if *color == Color::WHITE {
                art.push(line(FULL, paper.gray, 1.0));
            }
            ready(name, vec![Setting::Color(*color)], art)
        })
        .collect()
}

fn erasers(paper: &Paper) -> Vec<Ready> {
    [2, 4, 6, 9, 12, 15]
        .map(|radius| {
            let path = art::round(radius as f32);
            let width = 2 * radius;
            let art = vec![
                fill(path.clone(), rgb(0xffffff)),
                line(path, paper.ink, 1.4),
            ];
            let settings = vec![Setting::Width(Amount::To(width as f32))];
            ready(format!("{width} wide"), settings, art)
        })
        .into()
}

pub const EVERYDAY: [(&str, Symbol, Color); 12] = [
    ("Check", Symbol::Check, Color::GREEN),
    ("Cross", Symbol::Cross, Color::RED),
    ("Star", Symbol::Star, Color::AMBER),
    ("Heart", Symbol::Heart, Color::RED),
    ("Warning", Symbol::Warning, Color::AMBER),
    ("Question", Symbol::Question, Color::BLUE),
    ("Pointer", Symbol::Pointer, Color::INK),
    ("Clock", Symbol::Clock, Color::BLUE),
    ("Person", Symbol::Person, Color::GREEN),
    ("Lock", Symbol::Lock, Color::AMBER),
    ("Key", Symbol::Key, Color::INK),
    ("Info", Symbol::Info, Color::BLUE),
];

pub const MORE: [(&str, Symbol, Color); 12] = [
    ("Exclamation", Symbol::Exclamation, Color::RED),
    ("Plus", Symbol::Plus, Color::GREEN),
    ("Minus", Symbol::Minus, Color::RED),
    ("Hand", Symbol::Hand, Color::INK),
    ("Pin", Symbol::Pin, Color::RED),
    ("Flag", Symbol::Flag, Color::BLUE),
    ("Lamp", Symbol::Lamp, Color::AMBER),
    ("Thumb up", Symbol::ThumbUp, Color::GREEN),
    ("Thumb down", Symbol::ThumbDown, Color::RED),
    ("Smile", Symbol::Smile, Color::AMBER),
    ("Fire", Symbol::Fire, Color::RED),
    ("Eye", Symbol::Eye, Color::INK),
];

pub fn symbols(all: &[(&str, Symbol, Color)], paper: &Paper) -> Vec<Ready> {
    all.iter()
        .map(|(name, symbol, color)| {
            let art = art::symbol(symbol, paper.of(*color), paper);
            let settings = vec![Setting::Symbol(symbol.clone()), Setting::Color(*color)];
            ready(*name, settings, art)
        })
        .collect()
}

/// Those of the person, by their names.
pub fn own_symbols(pictures: &[OwnPicture], paper: &Paper) -> Vec<Ready> {
    pictures
        .iter()
        .map(|OwnPicture { name, .. }| {
            let symbol = Symbol::Own(name.clone());
            let art = art::symbol(&symbol, paper.gray, paper);
            ready(name, vec![Setting::Symbol(symbol)], art)
        })
        .collect()
}

/// Which way a strip lies that is taken out, and how its edges look.
pub type Strip = (&'static str, Across, Option<EdgeForm>);

pub const STRIPS: [Strip; 6] = [
    ("Straight across", Across::LeftToRight, None),
    ("Torn across", Across::LeftToRight, Some(EdgeForm::Torn)),
    ("Waves across", Across::LeftToRight, Some(EdgeForm::Waves)),
    ("Straight down", Across::TopToBottom, None),
    ("Torn down", Across::TopToBottom, Some(EdgeForm::Torn)),
    ("Waves down", Across::TopToBottom, Some(EdgeForm::Waves)),
];

pub fn strip_art(number: usize, paper: &Paper) -> Art {
    let (first, second) = match number {
        0 => ("M6 7H34V17H6Z", "M6 23H34V33H6Z"),
        1 => (
            "M6 7H34V16L30 19L26 16L22 19L18 16L14 19L10 16L6 19Z",
            "M6 24L10 21L14 24L18 21L22 24L26 21L30 24L34 21V33H6Z",
        ),
        2 => (
            "M6 7H34V16C29 21 25 12 20 16C15 20 11 12 6 17Z",
            "M6 23C11 18 15 26 20 22C25 18 29 27 34 22V33H6Z",
        ),
        3 => ("M7 6H17V34H7Z", "M23 6H33V34H23Z"),
        4 => (
            "M7 6H16L19 10L16 14L19 18L16 22L19 26L16 30L19 34H7Z",
            "M24 6H33V34H24L21 30L24 26L21 22L24 18L21 14L24 10Z",
        ),
        _ => (
            "M7 6H17C12 11 21 15 17 20C13 25 21 29 17 34H7Z",
            "M23 6H33V34H23C27 29 19 25 23 20C27 15 18 11 23 6Z",
        ),
    };
    art::halves(first, second, paper)
}

/// The button for a style of the person.
pub fn art_of(tool: Tool, style: &Style, paper: &Paper) -> Art {
    let color = paper.of(style.color);
    match tool {
        Tool::Arrow => arrow(
            color,
            drawn_width(style.width),
            gaps_of(style.line),
            style.start == Tip::Head,
            style.curved,
        ),
        Tool::Line => {
            vec![line("M9 31L31 9", color, drawn_width(style.width)).with_gaps(gaps_of(style.line))]
        }
        Tool::Shape => {
            let path = outline(style.form);
            let inside = style.inside.map(|color| fill(path, paper.of(color)));
            let edge = style.edge.map(|color| line(path, paper.of(color), 3.0));
            inside.into_iter().chain(edge).collect()
        }
        Tool::Text => letter(color, style.edge.map(on_screen)),
        Tool::Bubble => {
            let path = bubble(style.bubble);
            let inside = style.inside.map(|color| fill(path, paper.of(color)));
            let edge = style.edge.map(|color| line(path, paper.of(color), 2.4));
            let words = words_in(style.bubble, on_screen(style.color));
            inside.into_iter().chain(edge).chain([words]).collect()
        }
        Tool::Steps => {
            let letter = style.count != Count::Numbers;
            vec![
                art::step_ground(style.form, on_screen(style.color)),
                art::count(letter, on_screen(style.number_color)),
            ]
        }
        Tool::Symbol => art::symbol(&style.symbol, color, paper),
        Tool::Magnify => art::magnifier(on_screen(style.edge.unwrap_or(Color::WHITE))),
        Tool::Marker => vec![
            fill("M5 13H35V27H5Z", on_screen(style.color)),
            line("M9 20H31", on_screen(Color::INK), 2.4),
        ],
        tool => {
            let all = styles(tool, paper);
            let like_it = chosen(&all, style).unwrap_or(0);
            let like_it = all.into_iter().nth(like_it);
            like_it.map_or_else(|| vec![fill("M9 9H31V31H9Z", color)], |ready| ready.art)
        }
    }
}

fn drawn_width(width: f32) -> f32 {
    (width * 0.75).clamp(1.6, 7.0)
}

/// Everything about a style as settings, so that a style of the person goes the same way as any other order. Words and numbers belong
/// to one mark and not to a style.
pub fn settings_of(style: &Style) -> Vec<Setting> {
    let to = Amount::To;
    let mut all = vec![
        Setting::Color(style.color),
        Setting::Inside(style.inside),
        Setting::Edge(style.edge),
        Setting::EdgeWidth(to(style.edge_width)),
        Setting::Width(to(style.width)),
        Setting::Line(style.line),
        Setting::Start(style.start),
        Setting::End(style.end),
        Setting::StartSize(to(style.start_size)),
        Setting::EndSize(to(style.end_size)),
        Setting::SeeThrough(to(style.see_through * 100.0)),
        Setting::Curved(style.curved),
        Setting::Smooth(style.smooth),
        Setting::SquareTip(style.square_tip),
        Setting::FollowsText(style.follows_text),
        Setting::Form(style.form),
        Setting::Bubble(style.bubble),
        Setting::GrowsWithWords(style.grows),
        Setting::Symbol(style.symbol.clone()),
        Setting::Font(style.font.clone().unwrap_or_default()),
        Setting::Bold(style.bold),
        Setting::Italic(style.italic),
        Setting::Underlined(style.underlined),
        Setting::Align(style.align),
        Setting::Size(to(style.size)),
        Setting::LineSpace(to(style.line_space)),
        Setting::Count(style.count),
        Setting::NumberColor(style.number_color),
        Setting::Bigger(to(style.bigger)),
        Setting::Cover(style.cover),
        Setting::Strength(to(style.strength)),
        Setting::Alike(to(style.alike)),
        Setting::Everywhere(style.everywhere),
        Setting::Behind(style.behind),
        Setting::SoftEdge(to(style.soft_edge)),
        Setting::ColorsFromPicture(style.colors_from_picture),
        Setting::PicturesToo(style.pictures_too),
    ];
    all.push(Setting::Shadow(ShadowSetting::On(style.shadow.is_some())));
    if let Some(shadow) = style.shadow {
        all.extend(
            [
                ShadowSetting::Direction(shadow.direction),
                ShadowSetting::Color(shadow.color),
                ShadowSetting::Soft(to(shadow.soft)),
                ShadowSetting::Distance(to(shadow.distance)),
            ]
            .map(Setting::Shadow),
        );
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAPER: fn() -> Paper = || Paper::new(false);

    #[test]
    fn every_ready_style_has_its_own_name_and_a_picture() {
        for tool in Tool::ALL {
            let all = styles(tool, &PAPER());
            for (number, ready) in all.iter().enumerate() {
                assert!(!ready.art.is_empty() && !ready.settings.is_empty());
                let same = all.iter().position(|other| other.name == ready.name);
                assert_eq!(same, Some(number), "{tool:?}: {}", ready.name);
            }
            assert!(all.len() <= 12 && all.len() != 1, "{tool:?}");
        }
    }

    #[test]
    fn a_new_tool_begins_with_a_style_that_is_on_its_buttons() {
        let begins = |tool| chosen(&styles(tool, &PAPER()), &Style::of(tool));
        for tool in [Tool::Arrow, Tool::Shape, Tool::Text, Tool::Steps, Tool::Pen] {
            assert_eq!(begins(tool), Some(0), "{tool:?}");
        }
        assert_eq!(begins(Tool::Magnify), Some(5));
        assert_eq!(begins(Tool::Eraser), Some(4));
        assert_eq!(begins(Tool::Hide), Some(0));
    }

    #[test]
    fn the_width_decides_only_between_styles_that_are_else_the_same() {
        let all = styles(Tool::Arrow, &PAPER());
        let arrow = |width| Style {
            width,
            ..Style::of(Tool::Arrow)
        };
        for (width, name) in [(1.0, "Red"), (7.0, "Red"), (11.0, "Red, wide")] {
            let chosen = chosen(&all, &arrow(width)).unwrap();
            assert_eq!(all[chosen].name, name, "{width}");
        }
        let curved = Style {
            curved: true,
            ..arrow(7.0)
        };
        assert_eq!(chosen(&all, &curved), Some(5));
        let pink = Style {
            color: Color(1, 2, 3),
            ..arrow(4.0)
        };
        assert_eq!(chosen(&all, &pink), None, "nothing looks like it");
    }

    #[test]
    fn a_style_of_the_person_keeps_everything_but_words_and_numbers() {
        let style = Style {
            words: "Our cabin".into(),
            number: 7,
            see_through: 0.35,
            ..Style::of(Tool::Magnify)
        };
        let settings = settings_of(&style);
        assert!(settings.contains(&Setting::SeeThrough(Amount::To(35.0))));
        assert!(settings.contains(&Setting::Shadow(ShadowSetting::On(true))));
        assert!(settings.contains(&Setting::Font(String::new())));
        let of_one_mark = |it: &Setting| matches!(it, Setting::Words(_) | Setting::Number(_));
        assert!(!settings.iter().any(of_one_mark));
    }

    #[test]
    fn the_strips_have_six_edges_as_the_design_has() {
        let arts: Vec<Art> = (0..STRIPS.len())
            .map(|number| strip_art(number, &PAPER()))
            .collect();
        for (number, art) in arts.iter().enumerate() {
            assert_eq!(art.len(), 2);
            assert_eq!(arts.iter().position(|other| other == art), Some(number));
        }
    }
}
