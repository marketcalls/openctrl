//! Each tool with each of its settings, in the order of the design.

use super::*;
use crate::editor::{
    Across, Align, Behind, BubbleForm, Count, Cover, Crop, Dashes, Direction, EdgeForm, Form, Nth,
    Order, Ratio, ShadowSetting, Spot, Symbol, Tip, Use,
};
use ShadowSetting::{Direction as Falls, On, Soft};

#[test]
fn choosing_a_part() {
    let box_at = |at| vec![Order::Area(Form::Box, at)];
    check(
        &fresh(),
        vec![
            (
                "choose a circle around the cabin",
                vec![Order::Area(Form::Circle, at("cabin"))],
            ),
            ("select the area around the price", box_at(at("price"))),
            ("choose the form", box_at(at("form"))),
            (
                "choose the top left corner",
                box_at(At::Spot(Spot::TopLeft)),
            ),
            ("select the whole picture", box_at(At::Everything)),
            (
                "choose the part between the photo and the price",
                box_at(At::Between(Box::new(at("photo")), Box::new(at("price")))),
            ),
            (
                "choose everything that is light blue, more alike",
                vec![Order::SameColor(
                    Ok(color("light blue")),
                    vec![Setting::Alike(Steps(1.0))],
                )],
            ),
            (
                "choose everything white in the whole picture",
                vec![Order::SameColor(
                    Ok(color("white")),
                    vec![Setting::Everywhere(true)],
                )],
            ),
            (
                "choose everything that is red, only here",
                vec![Order::SameColor(
                    Ok(color("red")),
                    vec![Setting::Everywhere(false)],
                )],
            ),
            (
                "choose the same color as the button",
                vec![Order::SameColor(Err(at("button")), vec![])],
            ),
            (
                "choose everything that is white, how alike 30 percent",
                vec![Order::SameColor(
                    Ok(color("white")),
                    vec![Setting::Alike(To(30.0))],
                )],
            ),
        ],
    );
}

#[test]
fn what_happens_to_the_chosen_part() {
    check(
        &with_part(),
        vec![
            ("crop", vec![Order::Crop(Crop::To(At::Free))]),
            ("crop it", vec![Order::Crop(Crop::To(At::Free))]),
            ("delete it", vec![Order::TakeOut(Behind::FilledIn)]),
            (
                "cut it out and leave it empty",
                vec![Order::TakeOut(Behind::Empty)],
            ),
            (
                "take this part out and fill the hole",
                vec![Order::TakeOut(Behind::FilledIn)],
            ),
            ("lift it out", vec![Order::Lift(Behind::FilledIn)]),
            (
                "make it movable and leave it empty",
                vec![Order::Lift(Behind::Empty)],
            ),
            (
                "make it blue",
                vec![Order::Fill(color("blue"), At::Free, vec![])],
            ),
            (
                "hide it",
                vec![put(
                    Tool::Hide,
                    vec![Setting::Cover(Cover::BlackOut)],
                    At::Free,
                )],
            ),
            (
                "blur this",
                vec![put(Tool::Hide, vec![Setting::Cover(Cover::Blur)], At::Free)],
            ),
            ("let go", vec![Order::LetGo]),
            ("copy the words", vec![Order::Use(Use::CopyWords)]),
        ],
    );
}

/// If somebody hides one half, less would leave something for others to see.
#[test]
fn a_half_is_a_half() {
    let (crop, half) = (|crop| vec![Order::Crop(crop)], At::Half);
    let covered = |at| {
        let black = vec![Setting::Cover(Cover::BlackOut)];
        vec![put(Tool::Hide, black, at)]
    };
    check(
        &fresh(),
        vec![
            ("hide the top half", covered(half(Side::Above))),
            (
                "hide the lower half of the picture",
                covered(half(Side::Below)),
            ),
            ("hide the left half", covered(half(Side::Left))),
            ("hide the top third", covered(At::Spot(Spot::Top))),
            (
                "crop it to the right half",
                crop(Crop::To(half(Side::Right))),
            ),
            (
                "keep only the upper half",
                crop(Crop::To(half(Side::Above))),
            ),
            (
                "cut off the bottom half",
                crop(Crop::Off(half(Side::Below))),
            ),
            (
                "choose the left half",
                vec![Order::Area(Form::Box, half(Side::Left))],
            ),
            (
                "put an arrow in the top half",
                vec![put(Tool::Arrow, vec![], half(Side::Above))],
            ),
        ],
    );
}

#[test]
fn cropping() {
    let crop = |crop| vec![Order::Crop(crop)];
    check(
        &fresh(),
        vec![
            ("crop it to 16 by 9", crop(Crop::Ratio(Ratio(16, 9)))),
            ("Crop to 16:9.", crop(Crop::Ratio(Ratio(16, 9)))),
            (
                "crop the picture to four to three",
                crop(Crop::Ratio(Ratio(4, 3))),
            ),
            ("crop it square", crop(Crop::Ratio(Ratio(1, 1)))),
            ("crop to 800 by 600", crop(Crop::Size(800, 600))),
            ("crop it to 800x600 pixels", crop(Crop::Size(800, 600))),
            ("crop to the form", crop(Crop::To(at("form")))),
            (
                "crop it to the top left corner",
                crop(Crop::To(At::Spot(Spot::TopLeft))),
            ),
            ("keep only the form", crop(Crop::To(at("form")))),
            (
                "cut off the bottom",
                crop(Crop::Off(At::Spot(Spot::Bottom))),
            ),
            (
                "crop off the left side",
                crop(Crop::Off(At::Spot(Spot::Left))),
            ),
            (
                "cut everything to the right of the price",
                crop(Crop::Off(beyond(at("price"), Side::Right))),
            ),
            (
                "remove everything above number 2",
                crop(Crop::Off(beyond(At::Mark(number(2)), Side::Above))),
            ),
            (
                "crop everything to the left of Save off",
                crop(Crop::Off(beyond(at("Save"), Side::Left))),
            ),
        ],
    );
}

#[test]
fn cutting_out_a_strip() {
    let between = || At::Between(Box::new(at("photo")), Box::new(at("price")));
    let strip = |across, edge, gap| {
        vec![Order::CutOut {
            at: between(),
            across,
            edge,
            gap,
        }]
    };
    let (flat, upright) = (Across::LeftToRight, Across::TopToBottom);
    check(
        &fresh(),
        vec![
            (
                "cut out everything between the photo and the price",
                strip(flat, None, 0.0),
            ),
            (
                "cut out a strip between the photo and the price with a torn edge",
                strip(flat, Some(EdgeForm::Torn), 0.0),
            ),
            (
                "take out the strip between the photo and the price from top to bottom",
                strip(upright, None, 0.0),
            ),
            (
                "take out the vertical strip between the photo and the price with a gap of 10 points",
                strip(upright, None, 10.0),
            ),
            (
                "cut out the strip between the photo and the price across, with wavy edges and a gap of five",
                strip(flat, Some(EdgeForm::Waves), 5.0),
            ),
            (
                "take out the strip between the photo and the price with a faded edge",
                strip(flat, Some(EdgeForm::Fade), 0.0),
            ),
            (
                "cut out the strip between the photo and the price with a zigzag edge",
                strip(flat, Some(EdgeForm::Zigzag), 0.0),
            ),
        ],
    );
}

/// How an arrow can look, said while it is put.
#[test]
fn arrows() {
    use Setting::{Curved, End, EndSize, Line, SeeThrough, Shadow, Start, StartSize, Width};
    let arrow = |settings| vec![put(Tool::Arrow, settings, at("Save"))];
    check(
        &fresh(),
        vec![
            (
                "put a thick blue arrow on Save",
                arrow(vec![Width(Steps(1.0)), ink("blue")]),
            ),
            (
                "put a thin dashed arrow on Save",
                arrow(vec![Width(Steps(-1.0)), Line(Dashes::Dashes)]),
            ),
            (
                "draw a curved dotted green arrow to Save",
                arrow(vec![Curved(true), Line(Dashes::Dots), ink("green")]),
            ),
            (
                "put an arrow on Save in red with a dot at the start",
                arrow(vec![ink("red"), Start(Tip::Dot)]),
            ),
            (
                "put an arrow on Save with two heads",
                arrow(vec![Start(Tip::Head), End(Tip::Head)]),
            ),
            (
                "put an arrow with a head at both ends on Save",
                arrow(vec![Start(Tip::Head), End(Tip::Head)]),
            ),
            (
                "put an arrow without a head on Save",
                arrow(vec![End(Tip::Plain)]),
            ),
            (
                "put an arrow on Save with width 8",
                arrow(vec![Width(To(8.0))]),
            ),
            (
                "put an arrow on Save, 6 points wide, with a bigger head",
                arrow(vec![Width(To(6.0)), EndSize(Steps(1.0))]),
            ),
            (
                "put an arrow on Save with start size 3 and end size 5",
                arrow(vec![StartSize(To(3.0)), EndSize(To(5.0))]),
            ),
            (
                "put an arrow on Save that is half see-through",
                arrow(vec![SeeThrough(To(50.0))]),
            ),
            (
                "put an arrow on Save, 30% transparent",
                arrow(vec![SeeThrough(To(30.0))]),
            ),
            (
                "put a straight arrow on Save with a soft shadow to the bottom right",
                arrow(vec![
                    Curved(false),
                    Shadow(On(true)),
                    Shadow(Soft(Steps(1.0))),
                    Shadow(Falls(Direction::BottomRight)),
                ]),
            ),
            (
                "draw a red arrow from From to Book",
                vec![put(
                    Tool::Arrow,
                    vec![ink("red")],
                    from_to(at("From"), at("Book")),
                )],
            ),
            (
                "put a big arrow on Save",
                vec![
                    put(Tool::Arrow, vec![], at("Save")),
                    Order::Resize(Which::Chosen, Steps(1.0)),
                ],
            ),
            (
                "put arrows on Save, Cancel and Book",
                vec![put(Tool::Arrow, vec![], each(&["Save", "Cancel", "Book"]))],
            ),
            (
                "put an arrow on the name and the price",
                vec![put(Tool::Arrow, vec![], each(&["name", "price"]))],
            ),
            (
                "put an arrow in the middle",
                vec![put(Tool::Arrow, vec![], At::Spot(Spot::Middle))],
            ),
            ("point to Save", arrow(vec![])),
            ("red arrow on Save", arrow(vec![ink("red")])),
        ],
    );
}

#[test]
fn lines_and_the_pen_and_the_marker() {
    use Setting::{Curved, End, FollowsText, Line, SeeThrough, Smooth, SquareTip, Start, Width};
    let under = || beside(at("price"), Side::Below);
    check(
        &fresh(),
        vec![
            (
                "draw a dashed line from Save to Cancel",
                vec![put(
                    Tool::Line,
                    vec![Line(Dashes::Dashes)],
                    from_to(at("Save"), at("Cancel")),
                )],
            ),
            (
                "draw a blue line under the price with flat ends",
                vec![put(
                    Tool::Line,
                    vec![ink("blue"), Start(Tip::Flat), End(Tip::Flat)],
                    under(),
                )],
            ),
            (
                "draw a curved line under the price with a dot at the end",
                vec![put(Tool::Line, vec![Curved(true), End(Tip::Dot)], under())],
            ),
            (
                "underline the price in red",
                vec![put(Tool::Line, vec![ink("red")], under())],
            ),
            (
                "connect From and To with a red arrow",
                vec![put(
                    Tool::Arrow,
                    vec![ink("red")],
                    from_to(at("From"), at("To")),
                )],
            ),
            (
                "connect From to Book",
                vec![put(Tool::Line, vec![], from_to(at("From"), at("Book")))],
            ),
            (
                "underline the price by hand with a square tip, smoothed and 30 percent see-through",
                vec![put(
                    Tool::Pen,
                    vec![SquareTip(true), Smooth(true), SeeThrough(To(30.0))],
                    under(),
                )],
            ),
            (
                "highlight the price",
                vec![put(Tool::Marker, vec![], at("price"))],
            ),
            (
                "highlight From and To in green, following the line of text",
                vec![put(
                    Tool::Marker,
                    vec![ink("green"), FollowsText(true)],
                    each(&["From", "To"]),
                )],
            ),
            (
                "mark the price in yellow, more see-through and wider",
                vec![put(
                    Tool::Marker,
                    vec![ink("yellow"), SeeThrough(Steps(1.0)), Width(Steps(1.0))],
                    at("price"),
                )],
            ),
            (
                "mark the price with a red circle",
                vec![put(
                    Tool::Shape,
                    vec![Setting::Form(Form::Circle), ink("red")],
                    at("price"),
                )],
            ),
        ],
    );
}

#[test]
fn shapes() {
    use Setting::{Edge, EdgeWidth, Inside, Line, SeeThrough, Shadow};
    let shape = |form, mut more: Vec<Setting>| {
        more.insert(0, Setting::Form(form));
        vec![put(Tool::Shape, more, at("form"))]
    };
    check(
        &fresh(),
        vec![
            ("put a box around the form", shape(Form::Box, vec![])),
            (
                "draw a rounded box around the form",
                shape(Form::RoundedBox, vec![]),
            ),
            (
                "draw a triangle around the form",
                shape(Form::Triangle, vec![]),
            ),
            ("draw a star around the form", shape(Form::Star, vec![])),
            (
                "draw a hexagon around the form",
                shape(Form::Hexagon, vec![]),
            ),
            (
                "draw a diamond around the form",
                shape(Form::Diamond, vec![]),
            ),
            ("draw a teardrop around the form", shape(Form::Drop, vec![])),
            (
                "put a red frame around the form",
                shape(Form::Box, vec![ink("red")]),
            ),
            ("circle the form", shape(Form::Circle, vec![])),
            (
                "frame the form in blue",
                shape(Form::Box, vec![ink("blue")]),
            ),
            (
                "put a box around the form with a thick red edge",
                shape(
                    Form::Box,
                    vec![EdgeWidth(Steps(1.0)), Edge(Some(color("red")))],
                ),
            ),
            (
                "put a box around the form with a red edge and yellow inside",
                shape(
                    Form::Box,
                    vec![Edge(Some(color("red"))), Inside(Some(color("yellow")))],
                ),
            ),
            (
                "put a box around the form filled with yellow",
                shape(Form::Box, vec![Inside(Some(color("yellow")))]),
            ),
            (
                "put a box around the form, yellow inside, with a dashed edge",
                shape(
                    Form::Box,
                    vec![Inside(Some(color("yellow"))), Line(Dashes::Dashes)],
                ),
            ),
            (
                "put a box around the form with nothing inside and an edge width of 5",
                shape(Form::Box, vec![Inside(None), EdgeWidth(To(5.0))]),
            ),
            (
                "draw a circle without an edge around the form, 20 percent transparent",
                shape(Form::Circle, vec![Edge(None), SeeThrough(To(20.0))]),
            ),
            (
                "draw a circle around the form with a shadow",
                shape(Form::Circle, vec![Shadow(On(true))]),
            ),
            (
                "draw a big circle around the cabin",
                vec![
                    put(Tool::Shape, vec![Setting::Form(Form::Circle)], at("cabin")),
                    Order::Resize(Which::Chosen, Steps(1.0)),
                ],
            ),
        ],
    );
}

#[test]
fn symbols() {
    let beside_price = || beside(at("price"), Side::Right);
    let symbol = |symbol, mut more: Vec<Setting>| {
        more.insert(0, Setting::Symbol(symbol));
        vec![put(Tool::Symbol, more, beside_price())]
    };
    let mut sentences = Vec::new();
    for (name, known) in super::super::looks::SYMBOLS {
        for name in name.split('|') {
            sentences.push((
                format!("put a {name} next to the price"),
                symbol(known.clone(), vec![]),
            ));
        }
    }
    let sentences = sentences
        .iter()
        .map(|(text, orders)| (text.as_str(), orders.clone()));
    check(&fresh(), sentences.collect());
    check(
        &fresh(),
        vec![
            (
                "put a big red heart next to the price",
                symbol(Symbol::Heart, vec![Setting::Size(Steps(1.0)), ink("red")]),
            ),
            (
                "put a warning sign next to the price, size 40",
                symbol(Symbol::Warning, vec![Setting::Size(To(40.0))]),
            ),
            (
                "put a lock next to the price, a bit see-through, with a shadow",
                symbol(
                    Symbol::Lock,
                    vec![Setting::SeeThrough(Steps(0.5)), Setting::Shadow(On(true))],
                ),
            ),
            ("put a key next to the price", symbol(Symbol::Key, vec![])),
            (
                "put a person next to the price",
                symbol(Symbol::Person, vec![]),
            ),
            (
                "put my logo symbol next to the price",
                symbol(Symbol::Own("logo".into()), vec![]),
            ),
            (
                "put the symbol called logo next to the price",
                symbol(Symbol::Own("logo".into()), vec![]),
            ),
            (
                "put checks on From, To and Book",
                vec![put(
                    Tool::Symbol,
                    vec![Setting::Symbol(Symbol::Check)],
                    each(&["From", "To", "Book"]),
                )],
            ),
        ],
    );
}

#[test]
fn texts() {
    use Setting::{
        Bold, Edge, EdgeWidth, Font, Italic, LineSpace, SeeThrough, Shadow, Size, Underlined,
    };
    let text = |mut more: Vec<Setting>| {
        more.insert(0, words("Our cabin"));
        vec![put(Tool::Text, more, At::Free)]
    };
    check(
        &fresh(),
        vec![
            ("write Our cabin in bold", text(vec![Bold(true)])),
            (
                "write Our cabin in bold red letters",
                text(vec![Bold(true), ink("red")]),
            ),
            (
                "write Our cabin in italics and underlined",
                text(vec![Italic(true), Underlined(true)]),
            ),
            (
                "write Our cabin with a white edge",
                text(vec![Edge(Some(color("white")))]),
            ),
            (
                "write Our cabin with a thick black edge",
                text(vec![EdgeWidth(Steps(1.0)), Edge(Some(color("black")))]),
            ),
            (
                "write Our cabin in the font Garden Sans",
                text(vec![Font("Garden Sans".into())]),
            ),
            (
                "write Our cabin, centered",
                text(vec![Setting::Align(Align::Center)]),
            ),
            (
                "write Our cabin, aligned to the right",
                text(vec![Setting::Align(Align::Right)]),
            ),
            (
                "write Our cabin, left aligned, size 24",
                text(vec![Setting::Align(Align::Left), Size(To(24.0))]),
            ),
            (
                "write Our cabin with a line space of 1.5",
                text(vec![LineSpace(To(1.5))]),
            ),
            (
                "write Our cabin in big letters",
                text(vec![Size(Steps(1.0))]),
            ),
            (
                "write Our cabin much smaller, with a shadow and half transparent",
                text(vec![
                    Size(Steps(-2.0)),
                    Shadow(On(true)),
                    SeeThrough(To(50.0)),
                ]),
            ),
            ("add a text that says Our cabin", text(vec![])),
            (
                "add a red label that says Our cabin",
                vec![put(
                    Tool::Text,
                    vec![ink("red"), words("Our cabin")],
                    At::Free,
                )],
            ),
        ],
    );
}

#[test]
fn bubbles() {
    use Setting::{Bubble, Edge, GrowsWithWords, Inside, SeeThrough, Size};
    let bubble = |settings| vec![put(Tool::Bubble, settings, at("Save"))];
    let mut sentences = Vec::new();
    for (names, form) in super::super::looks::BUBBLES {
        for name in names.split('|') {
            let text = format!("put a {name} bubble on Save saying hello");
            sentences.push((text, bubble(vec![Bubble(*form), words("hello")])));
        }
    }
    let sentences = sentences
        .iter()
        .map(|(text, orders)| (text.as_str(), orders.clone()));
    check(&fresh(), sentences.collect());
    check(
        &fresh(),
        vec![
            (
                "put a speech bubble on Save that says 'free until Friday' with yellow inside",
                bubble(vec![
                    words("free until Friday"),
                    Inside(Some(color("yellow"))),
                ]),
            ),
            (
                "put a green bubble on Save saying hello, with white letters",
                bubble(vec![
                    ink("green"),
                    words("hello"),
                    Setting::NumberColor(color("white")),
                ]),
            ),
            (
                "put a bubble on Save saying hello, with a red edge, size 20",
                bubble(vec![
                    words("hello"),
                    Edge(Some(color("red"))),
                    Size(To(20.0)),
                ]),
            ),
            (
                "put a bubble on Save saying hello, left aligned, 10 percent see-through, growing with the words",
                bubble(vec![
                    words("hello"),
                    Setting::Align(Align::Left),
                    SeeThrough(To(10.0)),
                    GrowsWithWords(true),
                ]),
            ),
            (
                "add a note that says call back next to Save",
                vec![put(
                    Tool::Bubble,
                    vec![Bubble(BubbleForm::Note), words("call back")],
                    beside(at("Save"), Side::Right),
                )],
            ),
            ("put a bubble on Save", bubble(vec![])),
        ],
    );
}

#[test]
fn steps() {
    use Setting::{NumberColor, Size};
    let three = || each(&["From", "To", "Book"]);
    let steps = |settings| vec![put(Tool::Steps, settings, three())];
    check(
        &fresh(),
        vec![
            ("put numbers on From, To and Book", steps(vec![])),
            (
                "number From, To and Book with capital letters",
                steps(vec![Setting::Count(Count::Capitals)]),
            ),
            (
                "number From, To and Book with A B C",
                steps(vec![Setting::Count(Count::Capitals)]),
            ),
            (
                "number From, To and Book with a b c",
                steps(vec![Setting::Count(Count::Letters)]),
            ),
            (
                "number From, To and Book in blue, starting at 4",
                steps(vec![ink("blue"), Setting::Number(4)]),
            ),
            (
                "number From, To and Book with white numbers",
                steps(vec![NumberColor(color("white"))]),
            ),
            (
                "number From, To and Book as hexagons, a bit smaller",
                steps(vec![Setting::Form(Form::Hexagon), Size(Steps(-0.5))]),
            ),
            (
                "put a 3 on Save",
                vec![put(Tool::Steps, vec![Setting::Number(3)], at("Save"))],
            ),
            (
                "put step number 2 next to Save",
                vec![put(
                    Tool::Steps,
                    vec![Setting::Number(2)],
                    beside(at("Save"), Side::Right),
                )],
            ),
        ],
    );
}

#[test]
fn magnifying() {
    use Setting::{Bigger, Edge, EdgeWidth};
    let magnify = |settings| vec![put(Tool::Magnify, settings, at("price"))];
    check(
        &fresh(),
        vec![
            ("magnify the price", magnify(vec![])),
            (
                "show the price three times as big",
                magnify(vec![Bigger(To(3.0))]),
            ),
            (
                "show the price twice as big",
                magnify(vec![Bigger(To(2.0))]),
            ),
            ("magnify the price by 3", magnify(vec![Bigger(To(3.0))])),
            (
                "magnify the price 2.5 times",
                magnify(vec![Bigger(To(2.5))]),
            ),
            (
                "magnify the price as a box with a red edge",
                magnify(vec![Setting::Form(Form::Box), Edge(Some(color("red")))]),
            ),
            (
                "put a round magnifier on the price with an edge width of 4",
                magnify(vec![Setting::Form(Form::Circle), EdgeWidth(To(4.0))]),
            ),
        ],
    );
}

#[test]
fn hiding_and_making_simple() {
    use Setting::{ColorsFromPicture, PicturesToo, Strength};
    let hide = |cover, mut more: Vec<Setting>, at| {
        more.insert(0, Setting::Cover(cover));
        vec![put(Tool::Hide, more, at)]
    };
    let (black, blur, squares) = (Cover::BlackOut, Cover::Blur, Cover::Squares);
    let simple = |settings, at| vec![put(Tool::Simplify, settings, at)];
    check(
        &fresh(),
        vec![
            ("black out the name", hide(black, vec![], at("name"))),
            ("black the name out", hide(black, vec![], at("name"))),
            ("blur the name", hide(blur, vec![], at("name"))),
            ("pixelate the name", hide(squares, vec![], at("name"))),
            (
                "hide the name with squares",
                hide(squares, vec![], at("name")),
            ),
            (
                "put squares over the name",
                hide(squares, vec![], at("name")),
            ),
            (
                "put a black bar over the name",
                hide(black, vec![], at("name")),
            ),
            (
                "blur the phone numbers and the mail address strongly",
                hide(blur, vec![Strength(Steps(1.0))], At::Private),
            ),
            (
                "blur the name a little stronger",
                hide(blur, vec![Strength(Steps(0.5))], at("name")),
            ),
            (
                "hide the name with a blur, strength 80",
                hide(blur, vec![Strength(To(80.0))], at("name")),
            ),
            ("hide everything private", hide(black, vec![], At::Private)),
            ("hide all phone numbers", hide(black, vec![], At::Private)),
            ("blur all personal data", hide(blur, vec![], At::Private)),
            (
                "hide the name, the price and the card number",
                hide(
                    black,
                    vec![],
                    At::Each(vec![at("name"), at("price"), At::Private]),
                ),
            ),
            ("hide everything", hide(black, vec![], At::Everything)),
            (
                "hide everything below the price",
                hide(black, vec![], beyond(at("price"), Side::Below)),
            ),
            (
                "hide the top right corner",
                hide(black, vec![], At::Spot(Spot::TopRight)),
            ),
            ("simplify the form", simple(vec![], at("form"))),
            ("simplify the picture", simple(vec![], At::Everything)),
            (
                "simplify everything in one color",
                simple(vec![ColorsFromPicture(false)], At::Everything),
            ),
            (
                "simplify the form with the colors from the picture, words only",
                simple(
                    vec![ColorsFromPicture(true), PicturesToo(false)],
                    at("form"),
                ),
            ),
            (
                "simplify the form with boxes for pictures",
                simple(vec![PicturesToo(true)], at("form")),
            ),
            (
                "replace the words in the form with blue bars",
                simple(
                    vec![PicturesToo(false), ColorsFromPicture(false), ink("blue")],
                    at("form"),
                ),
            ),
        ],
    );
}

#[test]
fn filling_and_erasing() {
    use Setting::{Alike, SeeThrough, SoftEdge, Width};
    check(
        &fresh(),
        vec![
            (
                "fill the button with yellow",
                vec![Order::Fill(color("yellow"), at("button"), vec![])],
            ),
            (
                "color the button dark green",
                vec![Order::Fill(color("dark green"), at("button"), vec![])],
            ),
            (
                "make the button light blue, 20 percent see-through, more alike",
                vec![Order::Fill(
                    color("light blue"),
                    at("button"),
                    vec![SeeThrough(To(20.0)), Alike(Steps(1.0))],
                )],
            ),
            (
                "fill the box with #102030",
                vec![Order::Fill(
                    crate::editor::Color(0x10, 0x20, 0x30),
                    at("box"),
                    vec![],
                )],
            ),
            ("rub out the logo", vec![Order::Erase(at("logo"), vec![])]),
            (
                "remove the logo from the picture",
                vec![Order::Erase(at("logo"), vec![])],
            ),
            (
                "erase the sun with a soft edge and width 30",
                vec![Order::Erase(
                    at("sun"),
                    vec![SoftEdge(Steps(1.0)), Width(To(30.0))],
                )],
            ),
            (
                "erase the sun, half transparent",
                vec![Order::Erase(at("sun"), vec![SeeThrough(To(50.0))])],
            ),
        ],
    );
}

/// On the picture or in it: with marks on it, "the arrow" is one of them.
#[test]
fn a_mark_or_something_in_the_picture() {
    let text = || {
        put(
            Tool::Text,
            vec![words("hello")],
            beside(At::Mark(Which::Tool(Tool::Arrow, Nth::Only)), Side::Right),
        )
    };
    check(
        &marked(),
        vec![("write hello next to the arrow", vec![text()])],
    );
    check(
        &fresh(),
        vec![
            (
                "write hello next to the arrow",
                vec![put(
                    Tool::Text,
                    vec![words("hello")],
                    beside(at("arrow"), Side::Right),
                )],
            ),
            (
                "put an arrow on Save and write hello next to the arrow",
                vec![put(Tool::Arrow, vec![], at("Save")), text()],
            ),
        ],
    );
}
