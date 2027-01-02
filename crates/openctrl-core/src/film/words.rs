//! An order in words, for the answer when one of several could not be carried out. They are the plain English that a person says for it.

use super::{
    Back, CameraForm, CameraSize, Format, Grow, Millis, Moment, Order, Size, Speed, Stretch, Track,
    Use,
};
use crate::editor::{Amount, At, Corner, Side, Spot};

impl Order {
    pub fn in_words(&self) -> String {
        match self {
            Order::Play => "play".into(),
            Order::Pause => "pause".into(),
            Order::GoTo(Moment::By(steps)) => by(*steps),
            Order::GoTo(moment) => format!("go to {}", place(*moment)),
            Order::Listen(part) => format!("play {}", stretch(*part)),
            Order::Speed(Speed::Faster) => "faster".into(),
            Order::Speed(Speed::Slower) => "slower".into(),
            Order::Speed(Speed::Times(times)) => format!("{times} times the speed"),
            Order::Choose(from, to) => {
                format!("choose {}", stretch(Stretch::Between(*from, *to)))
            }
            Order::LetGo => "choose nothing".into(),
            Order::Zoom(None) => "show all of the timeline".into(),
            Order::Zoom(Some(steps)) if *steps < 0.0 => "zoom out".into(),
            Order::Zoom(Some(_)) => "zoom in".into(),
            Order::TrimStart(moment) => format!("cut off everything before {}", place(*moment)),
            Order::TrimEnd(moment) => format!("cut off everything after {}", place(*moment)),
            Order::KeepOnly(part) => format!("keep only {}", stretch(*part)),
            Order::CutOut(part) => format!("cut out {}", stretch(*part)),
            Order::CutOwnCommands => "cut out my commands".into(),
            Order::BringBack(back) => bring_back(*back),
            Order::Loudness(track, amount) => loudness(*track, *amount),
            Order::Sound(track, true) => format!("unmute {}", sound(*track)),
            Order::Sound(track, false) => format!("mute {}", sound(*track)),
            Order::Camera(is_on) => with_or_without("camera", *is_on),
            Order::CameraIn(corner) => format!("the camera {}", in_corner(*corner)),
            Order::CameraTo(side) => format!("move the camera {}", to_side(*side)),
            Order::CameraSize(grow) => format!("the camera {}", how_large(*grow)),
            Order::CameraForm(CameraForm::Round) => "the camera round".into(),
            Order::CameraForm(CameraForm::Box) => "the camera square".into(),
            Order::Pointer(is_on) => with_or_without("pointer", *is_on),
            Order::Hide(at, Stretch::Everything) => format!("hide {}", hidden(at)),
            Order::Hide(at, part) => format!("hide {} {}", hidden(at), stretch(*part)),
            Order::ShowAgain(None) => "show it again".into(),
            Order::ShowAgain(Some(number)) => format!("remove black box {number}"),
            Order::Undo(1) => "undo".into(),
            Order::Undo(steps) => format!("undo {steps} times"),
            Order::Redo(1) => "redo".into(),
            Order::Redo(steps) => format!("redo {steps} times"),
            Order::Original => "back to the original".into(),
            Order::Picture(moment) => format!("{} as a picture", place(*moment)),
            Order::Use(what) => use_of_it(what).into(),
        }
    }
}

fn place(moment: Moment) -> String {
    match moment {
        Moment::Here => "here".into(),
        Moment::At(time) => time.to_string(),
        Moment::AfterStart(Millis(0)) => "the start".into(),
        Moment::AfterStart(time) => format!("{} after the start", seconds(time.0)),
        Moment::BeforeEnd(Millis(0)) => "the end".into(),
        Moment::BeforeEnd(time) => format!("{} before the end", seconds(time.0)),
        Moment::By(steps) if steps < 0 => format!("{} ago", seconds(steps.unsigned_abs())),
        Moment::By(steps) => format!("{} from here", seconds(steps.unsigned_abs())),
        Moment::Mark(number) => format!("marker {number}"),
        Moment::NextMark => "the next marker".into(),
        Moment::MarkBefore => "the previous marker".into(),
    }
}

fn seconds(millis: u64) -> String {
    match millis {
        1_000 => "1 second".into(),
        millis => format!("{} seconds", millis as f64 / 1_000.0),
    }
}

fn by(steps: i64) -> String {
    const BACK: i64 = -Moment::ONE_PICTURE;
    match steps {
        Moment::ONE_PICTURE => return "one picture further".into(),
        BACK => return "one picture back".into(),
        _ => {}
    }
    let way = if steps < 0 { "back" } else { "forward" };
    format!("go {way} {}", seconds(steps.unsigned_abs()))
}

fn stretch(part: Stretch) -> String {
    match part {
        Stretch::Chosen => "this part".into(),
        Stretch::Between(from, to) => format!("from {} to {}", place(from), place(to)),
        Stretch::Everything => "everything".into(),
    }
}

fn bring_back(back: Back) -> String {
    match back {
        Back::Last => "bring it back".into(),
        Back::Number(number) => format!("bring back number {number}"),
        Back::Start => "bring back the start".into(),
        Back::End => "bring back the end".into(),
        Back::Part(part) => format!("bring back {}", stretch(part)),
        Back::OwnCommands => "bring back my commands".into(),
        Back::Everything => "bring back everything".into(),
    }
}

fn sound(track: Option<Track>) -> &'static str {
    match track {
        Some(Track::Voice) => "my voice",
        Some(Track::Computer) => "the computer",
        None => "the sound",
    }
}

fn loudness(track: Option<Track>, amount: Amount) -> String {
    let sound = sound(track);
    match amount {
        Amount::To(percent) => format!("{sound} to {percent} percent"),
        Amount::Steps(steps) => {
            let much = match steps.abs() {
                less if less < 1.0 => "a little ",
                more if more > 1.0 => "much ",
                _ => "",
            };
            let way = if steps < 0.0 { "quieter" } else { "louder" };
            format!("{sound} {much}{way}")
        }
    }
}

fn with_or_without(what: &str, is_on: bool) -> String {
    match is_on {
        true => format!("with the {what}"),
        false => format!("without the {what}"),
    }
}

fn in_corner(corner: Corner) -> &'static str {
    match corner {
        Corner::TopLeft => "top left",
        Corner::TopRight => "top right",
        Corner::BottomLeft => "bottom left",
        Corner::BottomRight => "bottom right",
        Corner::Middle => "in the middle",
    }
}

fn to_side(side: Side) -> &'static str {
    match side {
        Side::Left => "to the left",
        Side::Right => "to the right",
        Side::Above => "up",
        Side::Below => "down",
    }
}

fn how_large(grow: Grow) -> &'static str {
    match grow {
        Grow::Bigger => "bigger",
        Grow::Smaller => "smaller",
        Grow::To(CameraSize::Small) => "small",
        Grow::To(CameraSize::Medium) => "medium",
        Grow::To(CameraSize::Big) => "big",
    }
}

fn hidden(at: &At) -> String {
    let spot = |spot: Spot| match spot {
        Spot::TopLeft => "the top left corner",
        Spot::Top => "the top",
        Spot::TopRight => "the top right corner",
        Spot::Left => "the left",
        Spot::Middle => "the middle",
        Spot::Right => "the right",
        Spot::BottomLeft => "the bottom left corner",
        Spot::Bottom => "the bottom",
        Spot::BottomRight => "the bottom right corner",
    };
    match at {
        At::Named(name) => format!("\"{name}\""),
        At::Each(all) => {
            let all: Vec<String> = all.iter().map(hidden).collect();
            all.join(" and ")
        }
        At::Spot(it) => spot(*it).into(),
        At::Beyond(at, side) => {
            let way = match side {
                Side::Left => "to the left of",
                Side::Right => "to the right of",
                Side::Above => "above",
                Side::Below => "below",
            };
            format!("everything {way} {}", hidden(at))
        }
        At::Everything => "everything".into(),
        At::Private => "everything private".into(),
        // Drawn with the mouse, or nothing that a video has.
        _ => "this area".into(),
    }
}

fn use_of_it(what: &Use) -> &'static str {
    match what {
        Use::Copy => "copy it",
        Use::Save(Format::Mp4, _) => "save it",
        Use::Save(Format::Gif, Size::SMALL_GIF) => "save a small gif",
        Use::Save(Format::Gif, Size::MEDIUM_GIF) => "save a medium gif",
        Use::Save(Format::Gif, _) => "save it as a gif",
        Use::SaveAs(..) => "save it with a name",
        Use::Insert => "insert it",
        Use::Close => "close",
    }
}

#[cfg(test)]
mod tests {
    use crate::film::{Order, Said, Seen, understand};

    fn read(text: &str) -> Option<Vec<Order>> {
        match understand(text, &Seen::default()) {
            Said::Orders(orders) => Some(orders),
            _ => None,
        }
    }

    /// Whoever hears the words can say them, and they mean the same order again.
    #[test]
    fn an_order_is_called_as_a_person_says_it() {
        for text in [
            "play",
            "pause",
            "go to 0:30",
            "go to the start",
            "go to the next marker",
            "go back five seconds",
            "go forward 2.5 seconds",
            "one picture further",
            "one picture back",
            "play from 0:12 to 0:18",
            "faster",
            "slower",
            "1.5 times the speed",
            "choose from 0:12 to 0:18",
            "cut off everything before 0:05",
            "cut off everything after marker 2",
            "cut off the last ten seconds",
            "keep only from 0:30 to 0:45",
            "keep only this part",
            "cut out from 0:12 to 0:18",
            "cut out the first five seconds",
            "cut out my commands",
            "bring it back",
            "bring back number 3",
            "bring back the start",
            "bring back the end",
            "bring back from 0:12 to 0:18",
            "bring back my commands",
            "bring back everything",
            "my voice to 150 percent",
            "my voice a little louder",
            "the computer quieter",
            "the sound louder",
            "mute my voice",
            "turn on the computer sound",
            "no sound at all",
            "with the camera",
            "without the camera",
            "the camera bottom left",
            "move the camera to the left",
            "move the camera up",
            "the camera bigger",
            "the camera small",
            "the camera round",
            "the camera square",
            "with the pointer",
            "without the pointer",
            "hide the top right corner from 0:05 to 0:20",
            "hide \"Price\"",
            "hide everything below \"Price\"",
            "hide everything private",
            "show it again",
            "remove the second black box",
            "undo",
            "undo three times",
            "redo",
            "back to the original",
            "this moment as a picture",
            "copy it",
            "save it",
            "save it as a gif",
            "save a small gif",
            "save a medium gif",
            "insert it",
            "close",
        ] {
            let orders = read(text).unwrap_or_else(|| panic!("nobody understands {text}"));
            for order in orders {
                let words = order.in_words();
                assert_eq!(read(&words), Some(vec![order]), "{text}: {words}");
            }
        }
    }
}
