//! The camera and the pointer, which are only drawn in when the video is saved.

use super::reading::{Before, Now, on_or_off};
use crate::editor::said::phrase::Phrase;
use crate::editor::said::place::spot;
use crate::editor::{Corner, Side, Spot};
use crate::film::{CameraForm, CameraSize, Grow, Order};

const CAMERA: &str = "the camera|camera|my camera|my face|the face|the camera picture|the picture of the camera|the webcam|webcam|\
    my webcam|the little picture|the small picture|the picture of me|the camera image|the camera window|the camera circle|\
    the camera view|my video|my picture|my own picture";
const POINTER: &str = "the pointer and the clicks|pointer and clicks|the pointer and clicks|the pointer|pointer|the mouse pointer|\
    mouse pointer|the mouse|mouse|my mouse|the cursor|cursor|the clicks|clicks|my clicks|my pointer|the mouse and the clicks|\
    the click rings|the rings|the mouse cursor|the clicks and the pointer";

pub(super) fn read(p: Phrase, now: Now) -> Option<Vec<Order>> {
    let pointer = on_or_off(p, |p| p.eat(POINTER)).map(|is_on| vec![Order::Pointer(is_on)]);
    pointer
        .or_else(|| on_or_off(p, |p| camera(p, now)).map(|is_on| vec![Order::Camera(is_on)]))
        .or_else(|| changed(p, now))
}

/// "It" is the camera only if the order before was about it.
fn camera(p: &mut Phrase, now: Now) -> bool {
    p.eat(CAMERA) || now.before == Before::Camera && p.eat("it|this|that")
}

/// "Make the camera smaller and put it bottom left", "the camera round, in the top right corner".
fn changed(mut p: Phrase, now: Now) -> Option<Vec<Order>> {
    let before = p.read(|p| {
        // "A bigger camera", "a small round camera".
        p.skip("a|make|i want|show|with|give me|i want a");
        let mut looks = vec![look(p)?];
        looks.extend(p.read(look));
        p.eat(CAMERA).then_some(looks)
    });
    if before.is_none() {
        p.skip("make|put|move|set|show|turn|i want|have|change|let|bring|place|with|give|shrink|enlarge|leave");
        let verb = p.sentence.words[p.at.saturating_sub(1)].plain.clone();
        camera(&mut p, now).then_some(())?;
        if p.is_over() {
            let grow = match verb.as_str() {
                "shrink" => Grow::Smaller,
                "enlarge" => Grow::Bigger,
                _ => return None,
            };
            return Some(vec![Order::CameraSize(grow)]);
        }
    }
    let mut all = before.unwrap_or_default();
    while !p.is_over() {
        p.skip_and();
        let one = p.read(look).or_else(|| {
            p.skip("is|should be|be|make it|put it|a|as|into|to be|has to be");
            look(&mut p)
        });
        all.push(one?);
    }
    let is_once = |one: &Order| {
        let same = |other: &&Order| std::mem::discriminant(*other) == std::mem::discriminant(one);
        all.iter().filter(same).count() == 1
    };
    (!all.is_empty() && all.iter().all(is_once)).then_some(all)
}

/// One thing about it: how large, which form, or where.
fn look(p: &mut Phrase) -> Option<Order> {
    let size = p.read(|p| {
        p.skip("a bit|a little|a little bit|much|a lot|even|slightly|very|really|as|to");
        let size = p.one_of(&[
            ("bigger|larger|greater", Grow::Bigger),
            ("smaller|tinier", Grow::Smaller),
            (
                "small|tiny|little|small size|a small size",
                Grow::To(CameraSize::Small),
            ),
            (
                "medium|medium size|medium sized|middle sized|a medium size|middle size",
                Grow::To(CameraSize::Medium),
            ),
            (
                "big|large|huge|big size|large size|as big as possible|as large as possible",
                Grow::To(CameraSize::Big),
            ),
        ])?;
        p.skip("as possible|again");
        Some(Order::CameraSize(size))
    });
    let form = |p: &mut Phrase| {
        let form = p.one_of(&[
            ("round|circular|circle|a circle|in a circle|round again", CameraForm::Round),
            ("square|rectangular|box|a box|a rectangle|rectangle|with round corners|with rounded corners|round corners|\
              rounded corners|in a box|in a rectangle|not round|angular", CameraForm::Box),
        ])?;
        Some(Order::CameraForm(form))
    };
    size.or_else(|| p.read(form)).or_else(|| p.read(place))
}

fn place(p: &mut Phrase) -> Option<Order> {
    p.skip("in|into|to|on|at|onto|over to|down to|up to");
    if let Some(side) = p.read(|p| {
        let side = p.one_of(&[
            ("the left|left|the left side|further left|more to the left|the other side to the left", Side::Left),
            ("the right|right|the right side|further right|more to the right", Side::Right),
            ("the top|top|up|higher|the top edge", Side::Above),
            ("the bottom|bottom|down|lower|the bottom edge", Side::Below),
        ])?;
        // "Left" can go on with "top".
        let goes_on = p.begins("top|bottom|left|right|corner|upper|lower|hand");
        (!goes_on).then_some(side)
    }) {
        return Some(Order::CameraTo(side));
    }
    let corner = match spot(p)? {
        Spot::TopLeft => Corner::TopLeft,
        Spot::TopRight => Corner::TopRight,
        Spot::BottomLeft => Corner::BottomLeft,
        Spot::BottomRight => Corner::BottomRight,
        Spot::Left => return Some(Order::CameraTo(Side::Left)),
        Spot::Right => return Some(Order::CameraTo(Side::Right)),
        Spot::Top => return Some(Order::CameraTo(Side::Above)),
        Spot::Bottom => return Some(Order::CameraTo(Side::Below)),
        // The cutter says that it goes into corners only.
        Spot::Middle => Corner::Middle,
    };
    Some(Order::CameraIn(corner))
}
