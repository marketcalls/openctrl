//! What stands in the settings on the right, as plain data: which row, what it shows, and what a press on it does. `panel.rs` draws it.
//! So a test can read every row of every tool without opening a window.
//!
//! The settings of the tool that is taken stand first, and after them always the same: the sound, what is in the picture, and how it is
//! saved. So whoever looks for one of these finds it at the bottom with every tool.

use crate::editors::{Sign, percent};
use crate::film::tools::Tool;
use openctrl_core::editor::{Amount, Corner};
use openctrl_core::film::{
    Back, CameraForm, CameraSize, Changes, Cut, Format, Grow, Hidden, Kind, Loudness, Millis,
    Moment, Order, Part, Recorded, Size, Stretch, Track, Use,
};

/// Nobody makes a part shorter than this with the mouse.
pub const SHORTEST: Millis = Millis(100);
/// A new part is so long at first.
const AT_FIRST: Millis = Millis(5_000);
/// As it was recorded, in percent. More than that comes with "Louder".
const LOUDEST: f32 = 100.0;
/// For a moving GIF, which usually is up to 1000 pixels wide.
const MEDIUM: Size = Size::Within(640, 640);
const SMALL: Size = Size::Within(400, 400);

/// What a press does. Everything that changes the video is an order. The rest only changes what the window shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Press {
    Orders(Vec<Order>),
    /// One picture further, or back.
    Step {
        back: bool,
    },
    As(Format),
    Size(Size),
    /// One of the hidden places, by its id.
    Hidden(u64),
    Pull(Pull),
}

impl Press {
    /// What somebody can say instead. Nothing for what is no sentence of its own, such as the size of what is saved later.
    pub fn in_words(&self) -> Option<String> {
        match self {
            Press::Orders(orders) => match orders.as_slice() {
                [order] => Some(order.in_words()),
                _ => None,
            },
            Press::Step { back } => {
                let one = Moment::ONE_PICTURE;
                let step = Moment::By(if *back { -one } else { one });
                Some(Order::GoTo(step).in_words())
            }
            Press::As(_) | Press::Size(_) | Press::Hidden(_) | Press::Pull(_) => None,
        }
    }
}

/// One end of a part goes to this moment. Which orders that needs is known only when it happens, see [`orders_for`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pull {
    pub what: Pulled,
    /// As it was before.
    pub part: Part,
    pub end: End,
    pub to: Millis,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    From,
    To,
}

impl Pull {
    /// Neither end goes past the other.
    pub fn result(&self) -> Part {
        let Part { from, to } = self.part;
        match self.end {
            End::From => Part {
                from: self.to.min(Millis(to.0.saturating_sub(SHORTEST.0))),
                to,
            },
            End::To => Part {
                from,
                to: self.to.max(Millis(from.0 + SHORTEST.0)),
            },
        }
    }
}

/// What the person set that belongs to the window and not to the video.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ways {
    /// How the button "Save" saves it.
    pub format: Format,
    pub size: Size,
    /// The hidden place that is chosen, by its id.
    pub hidden: Option<u64>,
}

/// Everything that the rows depend on.
pub struct Now<'a> {
    pub recorded: &'a Recorded,
    pub changes: &'a Changes,
    pub chosen: Option<Part>,
    /// The hidden place that is chosen, by its id.
    pub hidden: Option<u64>,
    pub here: Millis,
    pub ways: &'a Ways,
    /// How large the file will be, such as "about 14 MB", if somebody knows.
    pub large: Option<&'a str>,
}

pub type Slide = crate::editors::Slide<Press>;

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    /// The beginning of a part of the settings. All but the first have a line above.
    Heading {
        title: &'static str,
        detail: Option<String>,
    },
    Slide(Slide),
    /// Beside each other, each as wide as the other.
    Buttons(Vec<(&'static str, Press)>),
    Strip {
        /// Empty for none.
        label: &'static str,
        choices: Vec<(&'static str, Press)>,
        chosen: Option<usize>,
    },
    Switch {
        label: &'static str,
        on: bool,
        press: Press,
    },
    Do {
        sign: Sign,
        label: &'static str,
        press: Press,
    },
    /// One of the places that are black for a time.
    Hidden {
        number: usize,
        id: u64,
        during: Part,
        chosen: bool,
    },
    Note(&'static str),
}

/// A part that the mouse can pull at both ends, in the timeline and with the two sliders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pulled {
    /// What stays of the video between its new start and its new end.
    Stays,
    /// The part that is chosen. If it is a cut, that one changes.
    Chosen,
    /// When the chosen hidden place is black.
    Hidden,
}

/// What the settings show for this tool.
pub fn of_tool(tool: Tool, now: &Now) -> Vec<Row> {
    let mut rows = own(tool, now);
    if !matches!(tool, Tool::Sound | Tool::Voice) {
        rows.extend(sound(now, false));
    }
    if !matches!(tool, Tool::Camera | Tool::Pointer) {
        rows.extend(in_the_picture(now));
    }
    rows.extend(save(tool, now));
    rows
}

fn heading(title: &'static str) -> Row {
    Row::Heading {
        title,
        detail: None,
    }
}

fn order(order: Order) -> Press {
    Press::Orders(vec![order])
}

fn switch(label: &'static str, on: bool, gives: impl Fn(bool) -> Order) -> Row {
    Row::Switch {
        label,
        on,
        press: order(gives(!on)),
    }
}

fn strip<T: PartialEq + Copy>(
    label: &'static str,
    all: &[(&'static str, T)],
    now: Option<T>,
    gives: impl Fn(T) -> Press,
) -> Row {
    Row::Strip {
        label,
        choices: all.iter().map(|(name, it)| (*name, gives(*it))).collect(),
        chosen: all.iter().position(|(_, it)| Some(*it) == now),
    }
}

fn own(tool: Tool, now: &Now) -> Vec<Row> {
    if tool.needs_a_picture() && now.recorded.kind == Kind::Sound {
        return vec![
            heading(tool.name()),
            Row::Note("This is only sound, without a picture."),
        ];
    }
    match tool {
        Tool::Trim => trim(now),
        Tool::CutOut => cut_out(now),
        Tool::Frame => frame(),
        Tool::Gif => gif(now),
        Tool::Sound => sound(now, true),
        Tool::Voice => voice(now),
        Tool::Camera => camera(now),
        Tool::Pointer => pointer(now),
        Tool::Hide => hide(now),
    }
}

fn trim(now: &Now) -> Vec<Row> {
    let part = pulled_part(Pulled::Stays, now).unwrap_or_default();
    let mut rows = vec![heading(Tool::Trim.name())];
    rows.extend(from_and_to(Pulled::Stays, part, now));
    rows.push(Row::Buttons(vec![
        ("Start here", order(Order::TrimStart(Moment::Here))),
        ("End here", order(Order::TrimEnd(Moment::Here))),
    ]));
    let (start, end) = (now.changes.start > Millis(0), now.changes.end.is_some());
    let back = [(start, Back::Start), (end, Back::End)].into_iter();
    let back = back.filter(|(is_off, _)| *is_off);
    let back: Vec<_> = back.map(|(_, back)| Order::BringBack(back)).collect();
    if !back.is_empty() {
        rows.push(Row::Do {
            sign: Sign::Undo,
            label: "Bring both ends back",
            press: Press::Orders(back),
        });
    }
    rows
}

fn cut_out(now: &Now) -> Vec<Row> {
    // Before something is chosen, the sliders stand where a new part would begin.
    let part = now.chosen.unwrap_or_else(|| a_new_part(now));
    let mut rows = vec![heading(Tool::CutOut.name())];
    rows.extend(from_and_to(Pulled::Chosen, part, now));
    let (name, does) = match chosen_cut(now) {
        Some((number, _)) => ("Bring it back", Order::BringBack(Back::Number(number))),
        None => ("Cut it out", Order::CutOut(Stretch::Chosen)),
    };
    rows.push(Row::Buttons(vec![
        (name, order(does)),
        ("Listen first", order(Order::Listen(Stretch::Chosen))),
    ]));
    rows
}

/// From where the person is, or the last seconds.
fn a_new_part(now: &Now) -> Part {
    let length = now.recorded.length;
    let long = AT_FIRST.min(length);
    let from = now.here.min(Millis(length.0 - long.0));
    Part {
        from,
        to: Millis(from.0 + long.0),
    }
}

/// The chosen part if it is cut out already, and its number in the list.
pub fn chosen_cut<'a>(now: &Now<'a>) -> Option<(usize, &'a Cut)> {
    let mut cuts = now.changes.cuts.iter().zip(1..);
    let (cut, number) = cuts.find(|(cut, _)| cut.is_out() && Some(cut.part) == now.chosen)?;
    Some((number, cut))
}

/// Where the part begins and ends now.
pub fn pulled_part(what: Pulled, now: &Now) -> Option<Part> {
    match what {
        Pulled::Stays => Some(Part {
            from: now.changes.start,
            to: now.changes.end.unwrap_or(now.recorded.length),
        }),
        Pulled::Chosen => now.chosen,
        // One that moves would stand still if it was hidden anew, so its time stays as it is.
        Pulled::Hidden => {
            let hidden = chosen_hidden(now)?.1;
            (hidden.places.len() == 1).then_some(hidden.during)
        }
    }
}

/// The hidden place that is chosen, and its number in the list.
pub fn chosen_hidden<'a>(now: &Now<'a>) -> Option<(usize, &'a Hidden)> {
    let mut all = now.changes.hidden.iter().zip(1..);
    let (hidden, number) = all.find(|(it, _)| Some(it.id) == now.hidden)?;
    Some((number, hidden))
}

/// What has to be done so that the part begins and ends there. All of it is one step to take back.
pub fn orders_for(what: Pulled, part: Part, now: &Now) -> Vec<Order> {
    let between = |part: Part| (Moment::At(part.from), Moment::At(part.to));
    let (from, to) = between(part);
    match what {
        Pulled::Stays => {
            let before = pulled_part(what, now).unwrap_or_default();
            let start = (before.from != part.from).then_some(Order::TrimStart(from));
            let end = (before.to != part.to).then_some(Order::TrimEnd(to));
            start.into_iter().chain(end).collect()
        }
        Pulled::Chosen => {
            let cut = chosen_cut(now).filter(|(_, cut)| cut.part != part);
            let again = cut.map(|(number, _)| {
                [
                    Order::BringBack(Back::Number(number)),
                    Order::CutOut(Stretch::Chosen),
                ]
            });
            let choose = Order::Choose(from, to);
            std::iter::once(choose)
                .chain(again.into_iter().flatten())
                .collect()
        }
        Pulled::Hidden => {
            let Some((number, hidden)) = chosen_hidden(now) else {
                return Vec::new();
            };
            let [place] = hidden.places.as_slice() else {
                return Vec::new();
            };
            let at = openctrl_core::editor::At::Area(place.area);
            vec![
                Order::ShowAgain(Some(number)),
                Order::Hide(at, Stretch::Between(from, to)),
            ]
        }
    }
}

/// The two sliders.
fn from_and_to(what: Pulled, part: Part, now: &Now) -> [Row; 2] {
    let length = now.recorded.length;
    let seconds = |time: Millis| time.0 as f32 / 1_000.0;
    let slide = |label, value, end| {
        let gives = move |value: f32| {
            let to = Millis((f64::from(value) * 1_000.0).round() as u64).min(length);
            Press::Pull(Pull {
                what,
                part,
                end,
                to,
            })
        };
        let slide = Slide::new(
            label,
            seconds(value),
            (0.0, seconds(length).max(0.1)),
            gives,
        );
        Row::Slide(slide.step(0.1).shown(clock))
    };
    [
        slide("From", part.from, End::From),
        slide("To", part.to, End::To),
    ]
}

/// Of seconds, as the timeline shows it.
fn clock(seconds: f32) -> String {
    Millis((f64::from(seconds) * 1_000.0).round() as u64).to_string()
}

fn frame() -> Vec<Row> {
    vec![
        heading(Tool::Frame.name()),
        Row::Buttons(vec![
            ("One back", Press::Step { back: true }),
            ("One further", Press::Step { back: false }),
        ]),
        this_moment(),
    ]
}

fn this_moment() -> Row {
    Row::Do {
        sign: Sign::Frame,
        label: "This moment as a picture",
        press: order(Order::Picture(Moment::Here)),
    }
}

fn gif(now: &Now) -> Vec<Row> {
    let sizes = [("Usual", Size::Usual), ("Medium", MEDIUM), ("Small", SMALL)];
    vec![
        heading(Tool::Gif.name()),
        strip("GIF size", &sizes, Some(now.ways.size), Press::Size),
        Row::Buttons(vec![(
            "Save the GIF",
            order(Order::Use(Use::Save(Format::Gif, now.ways.size))),
        )]),
        Row::Note("It has no sound. Short ones are best."),
    ]
}

fn loudness(label: &'static str, track: Track, now: &Now) -> Option<Row> {
    now.recorded.tracks.number(track)?;
    let Loudness {
        percent: now,
        is_on,
    } = now.changes.loudness(track);
    let value = if is_on { f32::from(now) } else { 0.0 };
    let gives = move |value: f32| order(Order::Loudness(Some(track), Amount::To(value)));
    let slide = Slide::new(label, value, (0.0, LOUDEST), gives);
    Some(Row::Slide(slide.step(5.0).shown(percent)))
}

fn has_sound(now: &Now) -> bool {
    let tracks = [Track::Voice, Track::Computer].into_iter();
    let mut there = tracks.filter(|it| now.recorded.tracks.number(*it).is_some());
    there.any(|it| now.changes.loudness(it).is_on)
}

/// A quiet microphone needs more than the slider has.
fn louder(track: Option<Track>) -> Row {
    let by = |steps| order(Order::Loudness(track, Amount::Steps(steps)));
    Row::Buttons(vec![("Quieter", by(-1.0)), ("Louder", by(1.0))])
}

/// `is_own` is for the tool itself, which has more than the other tools show of it.
fn sound(now: &Now, is_own: bool) -> Vec<Row> {
    let mut rows = vec![heading(Tool::Sound.name())];
    rows.extend(loudness("My voice", Track::Voice, now));
    rows.extend(loudness("Computer", Track::Computer, now));
    if rows.len() == 1 {
        rows.push(Row::Note("No sound was recorded."));
        return rows;
    }
    rows.push(switch("No sound at all", !has_sound(now), |is_silent| {
        Order::Sound(None, !is_silent)
    }));
    if is_own {
        rows.push(louder(None));
    }
    rows
}

fn voice(now: &Now) -> Vec<Row> {
    let mut rows = vec![heading(Tool::Voice.name())];
    let Some(slide) = loudness("My voice", Track::Voice, now) else {
        rows.push(Row::Note("Your voice was not recorded."));
        return rows;
    };
    rows.push(slide);
    rows.push(louder(Some(Track::Voice)));
    rows.push(switch(
        "My voice in the video",
        now.changes.voice.is_on,
        |on| Order::Sound(Some(Track::Voice), on),
    ));
    let own = now.changes.cuts.iter().filter(|it| it.is_own_command());
    let (out, back): (Vec<_>, Vec<_>) = own.partition(|it| it.is_out());
    if !(out.is_empty() && back.is_empty()) {
        rows.push(switch(
            "What I said to openctrl",
            out.is_empty(),
            |on| match on {
                true => Order::BringBack(Back::OwnCommands),
                false => Order::CutOwnCommands,
            },
        ));
    }
    rows
}

const SIZES: [(&str, CameraSize); 3] = [
    ("Small", CameraSize::Small),
    ("Medium", CameraSize::Medium),
    ("Big", CameraSize::Big),
];

fn camera_and_its_size(now: &Now) -> Vec<Row> {
    let camera = now.changes.camera;
    let size = camera.is_on.then_some(camera.size);
    vec![
        switch("Camera", camera.is_on, Order::Camera),
        strip("Its size", &SIZES, size, |it| {
            order(Order::CameraSize(Grow::To(it)))
        }),
    ]
}

fn camera(now: &Now) -> Vec<Row> {
    let mut rows = vec![heading(Tool::Camera.name())];
    if !now.recorded.tracks.camera {
        rows.push(Row::Note("The camera was not recorded."));
        return rows;
    }
    rows.extend(camera_and_its_size(now));
    let camera = now.changes.camera;
    let corner = camera.is_on.then_some(camera.corner);
    let goes = |it| order(Order::CameraIn(it));
    let above = [("Left", Corner::TopLeft), ("Right", Corner::TopRight)];
    let below = [("Left", Corner::BottomLeft), ("Right", Corner::BottomRight)];
    rows.push(strip("At the top", &above, corner, goes));
    rows.push(strip("Below", &below, corner, goes));
    let forms = [("Round", CameraForm::Round), ("Box", CameraForm::Box)];
    let form = camera.is_on.then_some(camera.form);
    rows.push(strip("Its form", &forms, form, |it| {
        order(Order::CameraForm(it))
    }));
    rows
}

fn pointer(now: &Now) -> Vec<Row> {
    let row = match now.recorded.tracks.pointer {
        true => switch("Pointer and clicks", now.changes.pointer, Order::Pointer),
        false => Row::Note("The pointer was not recorded."),
    };
    vec![heading(Tool::Pointer.name()), row]
}

fn in_the_picture(now: &Now) -> Vec<Row> {
    let tracks = now.recorded.tracks;
    let pointer = tracks
        .pointer
        .then(|| switch("Pointer and clicks", now.changes.pointer, Order::Pointer));
    let camera = tracks.camera.then(|| camera_and_its_size(now));
    let rows: Vec<_> = pointer
        .into_iter()
        .chain(camera.into_iter().flatten())
        .collect();
    match rows.is_empty() {
        true => rows,
        false => std::iter::once(heading("In the picture"))
            .chain(rows)
            .collect(),
    }
}

fn hide(now: &Now) -> Vec<Row> {
    let mut rows = vec![heading(Tool::Hide.name())];
    let all = now.changes.hidden.iter().zip(1..);
    let all: Vec<_> = all
        .map(|(hidden, number)| Row::Hidden {
            number,
            id: hidden.id,
            during: hidden.during,
            chosen: now.hidden == Some(hidden.id),
        })
        .collect();
    rows.push(Row::Note(match all.is_empty() {
        true => "Draw a box on the picture. What is in it becomes black from the beginning to the end, and then you say from when to when.",
        false => "Draw a box on the picture to hide more.",
    }));
    rows.extend(all);
    if let Some((number, _)) = chosen_hidden(now) {
        let part = pulled_part(Pulled::Hidden, now);
        rows.extend(
            part.into_iter()
                .flat_map(|it| from_and_to(Pulled::Hidden, it, now)),
        );
        rows.push(Row::Buttons(vec![(
            "Show it again",
            order(Order::ShowAgain(Some(number))),
        )]));
    }
    rows
}

fn save(tool: Tool, now: &Now) -> Vec<Row> {
    let mut rows = vec![Row::Heading {
        title: "Save as",
        detail: now.large.map(Into::into),
    }];
    if now.recorded.kind == Kind::Sound {
        rows.push(Row::Note("A video with a black picture."));
        return rows;
    }
    let formats = [("Video", Format::Mp4), ("Moving GIF", Format::Gif)];
    rows.push(strip("", &formats, Some(now.ways.format), Press::As));
    if tool != Tool::Frame {
        rows.push(this_moment());
    }
    rows
}
