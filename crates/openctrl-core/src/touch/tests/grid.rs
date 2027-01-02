use super::*;
use crate::action::Click;
use crate::wish::Wish;
use std::{cell::RefCell, rc::Rc};

/// 800 by 600 points, and nothing in it has a name. `shows` stands for what it looks like.
pub fn board(shows: u8) -> Desk {
    Desk {
        picture: Some(looks_like(shows)),
        written: Some(vec![]),
        ..Desk::new(vec![])
    }
}

fn looks_like(shows: u8) -> Picture {
    Picture {
        png: [shows].into(),
        place: Place {
            x: 0.0,
            y: 30.0,
            width: 800.0,
            height: 600.0,
        },
    }
}

pub fn grid(text: &str, desk: &mut Desk) -> Numbered {
    match says(text, desk) {
        Touched::Which(numbered @ Numbered::Points(_)) => numbered,
        other => panic!("{other:?}"),
    }
}

/// By the real rules, and nobody is there to say yes.
fn then(text: &str, numbered: &Numbered, desk: &mut Desk) -> Touched {
    let touch = read_number(text, numbered).unwrap_or_else(|| panic!("{text}"));
    let rules = Rules::default();
    let judge =
        move |action: &Action, target: &Target, told: &Told| rules.judge(action, target, told);
    carry_out(&touch, desk, Some(System::Mac), &judge)
}

fn closer(text: &str, numbered: &Numbered, desk: &mut Desk) -> Numbered {
    match then(text, numbered, desk) {
        Touched::Which(numbered) => numbered,
        other => panic!("{other:?}"),
    }
}

fn click(x: f32, y: f32, how: Click) -> Action {
    Action::ClickAt { x, y, how }
}

pub fn word(text: &str, x: f32, y: f32) -> Vec<Word> {
    vec![Word {
        text: text.into(),
        place: Place {
            x,
            y,
            width: 40.0,
            height: 12.0,
        },
    }]
}

#[test]
fn a_grid_covers_the_window_with_numbers_that_can_be_said() {
    let sizes = [
        (800.0, 600.0),
        (3840.0, 2160.0),
        (300.0, 90.0),
        (20.0, 4000.0),
    ];
    for (width, height) in sizes {
        let mut desk = board(1);
        let place = Place {
            width,
            height,
            ..desk.picture.as_ref().unwrap().place
        };
        desk.picture.as_mut().unwrap().place = place;
        let points = grid("show grid", &mut desk).places();
        assert!(
            !points.is_empty() && number(points.len() - 1) <= 99,
            "{width} {height}"
        );
        assert!(points.iter().all(|point| place.holds(*point)));
        // From left to right, and then the next line.
        let next = |pair: &[Place]| pair[0].y < pair[1].y || pair[0].x < pair[1].x;
        assert!(points.windows(2).all(next));
    }
}

impl Place {
    fn holds(self, point: Place) -> bool {
        let (right, bottom) = (self.x + self.width, self.y + self.height);
        (self.x..right).contains(&point.x) && (self.y..bottom).contains(&point.y)
    }
}

#[test]
fn everybody_says_it_a_little_differently() {
    for text in [
        "show grid",
        "Show the grid.",
        "show me a grid",
        "please show me the grid",
        "grid",
    ] {
        assert_eq!(read(text), Some(Touch::ShowGrid), "{text}");
    }
    for text in ["show grid lines", "what is a grid", "show the power grid"] {
        assert_eq!(read(text), None, "{text}");
    }
}

#[test]
fn the_first_number_comes_closer_and_the_second_one_clicks() {
    let mut desk = board(1);
    let coarse = grid("show the grid", &mut desk);
    let near = coarse.places()[8];
    let fine = closer("nine", &coarse, &mut desk);
    assert_eq!(desk.did, []);
    let points = fine.places();
    assert!(
        points.len() >= 9 && number(points.len() - 1) <= 99,
        "{}",
        points.len()
    );
    let is_near =
        |point: &Place| (point.x - near.x).abs() < 70.0 && (point.y - near.y).abs() < 60.0;
    assert!(points.iter().all(is_near));
    assert!((points[1].x - points[0].x) < 40.0);
    assert_eq!(then("2", &fine, &mut desk), done("Clicked there"));
    assert_eq!(desk.did, [click(points[1].x, points[1].y, Click::Once)]);
}

#[test]
fn a_click_can_be_said_at_once() {
    let mut desk = board(1);
    let coarse = grid("show grid", &mut desk);
    let (one, two) = (coarse.places()[0], coarse.places()[11]);
    assert_eq!(then("click 12", &coarse, &mut desk), done("Clicked there"));
    assert_eq!(
        then("right click on twelve", &coarse, &mut desk),
        done("Right-clicked there")
    );
    for text in [
        "drag 1 to 12",
        "drag from one to twelve",
        "draw a line from 1 to 12",
        "move 1 onto 12",
    ] {
        assert_eq!(
            then(text, &coarse, &mut desk),
            done("Dragged it there"),
            "{text}"
        );
    }
    let drag = Action::DragAt {
        from: (one.x, one.y),
        to: (two.x, two.y),
    };
    assert_eq!(desk.did[0], click(two.x, two.y, Click::Once));
    assert_eq!(desk.did[1], click(two.x, two.y, Click::Right));
    assert_eq!(
        desk.did[2..],
        [drag.clone(), drag.clone(), drag.clone(), drag]
    );
    for text in [
        "100",
        "0",
        "drag 1",
        "drag 1 to 100",
        "scroll down",
        "draw 7",
        "draw a house",
        "",
    ] {
        assert_eq!(read_number(text, &coarse), None, "{text}");
    }
}

/// The rules know the words that stand there, as in a click by the AI.
#[test]
fn what_is_painted_there_can_still_ask() {
    let mut desk = board(1);
    let coarse = grid("show grid", &mut desk);
    let at = coarse.places()[11];
    let refused = Touched::Over(Outcome::Refused);
    for words in ["Delete", "Buy"] {
        desk.written = Some(vec![word(words, at.x - 20.0, at.y - 6.0)]);
        assert_eq!(then("click 12", &coarse, &mut desk), refused, "{words}");
        assert_eq!(then("drag 1 to 12", &coarse, &mut desk), refused, "{words}");
    }
    assert_eq!(desk.did, []);
    // Somewhere else, it does not matter. And nothing says that it is one of these where nobody can read what stands there.
    for written in [Some(vec![word("Delete", 700.0, 500.0)]), None] {
        desk.written = written;
        assert_eq!(then("click 12", &coarse, &mut desk), done("Clicked there"));
    }
}

/// Says yes to everything.
struct Willing;

impl Person for Willing {
    fn show(&mut self, _: Scene) {}

    fn allows(&mut self, _: &Question, _: bool, _: &Signal) -> Consent {
        Consent::Yes
    }

    fn answers(&mut self, _: &str, _: &str, _: &[String], _: &Signal) -> Option<Wish> {
        None
    }

    fn wait_for_resume(&mut self, _: &Signal) {}

    fn added(&mut self) -> Vec<Wish> {
        vec![]
    }
}

/// The person said yes to the price that they saw in the question.
#[test]
fn a_yes_ends_with_another_price_in_the_picture() {
    let mut desk = board(1);
    let coarse = grid("show grid", &mut desk);
    let at = coarse.places()[11];
    let shop = |price: &str| {
        let price = word(price, at.x - 20.0, at.y - 40.0);
        vec![price, word("OK", at.x - 20.0, at.y - 6.0)]
    };
    let rules = Rules::default();
    let judge =
        move |action: &Action, target: &Target, told: &Told| rules.judge(action, target, told);
    for (shows, price, clicks) in [(1, "$5", 1), (1, "$50", 0), (2, "$5", 0)] {
        desk.did.clear();
        (desk.picture, desk.written) = (Some(looks_like(1)), Some(shop("$5")));
        // One look before the question, and one after it.
        desk.later = Some((desk.looked + 1, looks_like(shows), shop(price)));
        let touch = read_number("click 12", &coarse).unwrap();
        let end = carry_out_with(&mut Willing, &touch, &mut desk, Some(System::Mac), &judge);
        assert_eq!(desk.did.len(), clicks, "{shows} {price}: {end:?}");
        assert_eq!(end == done("Clicked there"), clicks == 1, "{end:?}");
    }
}

/// "Resign" stands beside the board. It is a button that the list knows, and nobody clicks on it here.
#[test]
fn a_listed_button_beside_the_point_says_nothing_about_it() {
    let mut desk = board(1);
    let coarse = grid("show grid", &mut desk);
    let at = coarse.places()[11];
    let mut resign = controls(&[(Role::Button, "Resign")]);
    resign[0].place = Place {
        x: at.x + 15.0,
        y: at.y - 10.0,
        width: 60.0,
        height: 20.0,
    };
    let near = Rc::new(RefCell::new(Vec::new()));
    let heard = near.clone();
    let judge = move |action: &Action, target: &Target, told: &Told| {
        let near = told.written_there.clone().unwrap().near;
        heard.borrow_mut().push(near.clone());
        fake::ask(action, target, &format!("Buy {}", near.join(" ")))
    };
    for (listed, expected) in [(resign, vec![]), (vec![], vec!["Resign".to_owned()])] {
        desk.controls = listed;
        desk.written = Some(vec![word("Resign", at.x + 20.0, at.y - 6.0)]);
        let touch = read_number("click 12", &coarse).unwrap();
        let end = carry_out_with(&mut Willing, &touch, &mut desk, Some(System::Mac), &judge);
        assert_eq!(end, done("Clicked there"));
        // Before the question and after the yes.
        let heard = std::mem::take(&mut *near.borrow_mut());
        assert_eq!(heard, [expected.clone(), expected]);
    }
}

#[test]
fn nothing_is_clicked_where_it_looks_different_by_now() {
    let mut desk = board(1);
    let coarse = grid("show grid", &mut desk);
    desk.picture = Some(looks_like(2));
    for text in ["click 12", "drag 1 to 12"] {
        let Touched::Over(Outcome::Said(why)) = then(text, &coarse, &mut desk) else {
            panic!("{text}")
        };
        assert!(why.starts_with("It looks different there now"), "{why}");
    }
    // To come closer is no click, and what it shows now is what counts from here on.
    let fine = closer("12", &coarse, &mut desk);
    assert_eq!(then("1", &fine, &mut desk), done("Clicked there"));
    let mut moved = looks_like(2);
    moved.place.x += 10.0;
    for picture in [Some(moved), None] {
        desk.picture = picture;
        for text in ["1", "click 1"] {
            let Touched::Over(Outcome::Said(why)) = then(text, &fine, &mut desk) else {
                panic!("{text}")
            };
            assert!(why.starts_with("The window has moved"), "{why}");
        }
    }
    // Another one that is just as large and looks the same, such as a second empty document.
    desk.picture = Some(looks_like(2));
    desk.window = 7;
    let Touched::Over(Outcome::Said(why)) = then("1", &fine, &mut desk) else {
        panic!("clicked in another window")
    };
    assert!(why.starts_with("The window has moved"), "{why}");
    assert_eq!(desk.did.len(), 1);
}

#[test]
fn without_a_picture_it_says_what_is_missing() {
    let mut nothing = looks_like(1);
    nothing.place.height = 0.0;
    for picture in [None, Some(nothing)] {
        let mut desk = board(1);
        desk.picture = picture;
        let Touched::Over(Outcome::Said(why)) = says("show grid", &mut desk) else {
            panic!("a grid over nothing")
        };
        assert!(why.contains("Screen Recording"), "{why}");
    }
}

#[test]
fn one_numbered_thing_is_dragged_to_another() {
    let names = [
        (Role::Row, "Report"),
        (Role::Row, "Notes"),
        (Role::Row, "Old"),
    ];
    let mut desk = Desk::new(controls(&names));
    let numbered = Numbered::Controls(desk.controls.clone());
    let touch = read_number("drag 1 to 3", &numbered).unwrap();
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    let drag = |desk: &mut Desk| carry_out(&touch, desk, Some(System::Mac), &go);
    assert_eq!(drag(&mut desk), done("Dragged it there"));
    let (from, to) = (desk.controls[0].id, desk.controls[2].id);
    assert_eq!(desk.did, [Action::Drag { from, to }]);
    desk.controls[2].name = "New".into();
    let Touched::Over(Outcome::Said(why)) = drag(&mut desk) else {
        panic!("dragged it to something else")
    };
    assert!(why.starts_with("It is not there any more"), "{why}");
    for text in [
        "drag 1",
        "drag 1 to 4",
        "draw a line from 1 to 3",
        "move 1 and 3",
    ] {
        assert_eq!(read_number(text, &numbered), None, "{text}");
    }
}
