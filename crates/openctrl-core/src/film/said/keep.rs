//! What happens with the finished video, and taking back.

use super::reading::{Now, reads_on, wants_more};
use super::when::moment;
use crate::editor;
use crate::editor::said::amount::{count, percent};
use crate::editor::said::phrase::Phrase;
use crate::film::{Format, Moment, Order, Size, Use};
use crate::spoken::plain_words;

const IT: &str = "it|this|that|the video|this video|the recording|the film|everything|all of it|the result|the finished video|\
    my video|my recording|the whole video|video";
/// In words.
const LONGEST_NAME: usize = 20;
const FORMATS: &[(&str, Format)] = &[
    (
        "mp4|an mp4|a mp4|m p 4|m p four|mp four|mp 4|an mp 4|a video|video|a video file|video file|mp4 file|an mp4 file|a film|\
         mpeg 4|an mpeg",
        Format::Mp4,
    ),
    (
        "gif|a gif|g i f|a g i f|gif file|a gif file|moving gif|a moving gif|animated gif|an animated gif|gift|jif|a jif|\
         moving picture|a moving picture|animation|an animation|animated picture|an animated picture",
        Format::Gif,
    ),
];

/// As somebody says it. What that is in pixels depends on what it becomes.
#[derive(Clone, Copy)]
enum Large {
    Small,
    Medium,
    Full,
    As(Size),
}

impl Large {
    /// For a moving GIF these are the sizes of its buttons. Half a video is still larger than the usual GIF.
    fn of(self, format: Format) -> Option<Size> {
        Some(match (self, format) {
            (Large::As(size), _) => size,
            (Large::Small, Format::Gif) => Size::SMALL_GIF,
            (Large::Medium, Format::Gif) => Size::MEDIUM_GIF,
            (Large::Full, Format::Gif) => Size::AS_RECORDED,
            (Large::Small, Format::Mp4) => Size::Percent(50),
            (Large::Medium, Format::Mp4) => return None,
            (Large::Full, Format::Mp4) => Size::Percent(100),
        })
    }
}

pub(super) fn read(p: Phrase, now: Now) -> Option<Vec<Order>> {
    const READERS: [fn(Phrase, Now) -> Option<Order>; 5] =
        [taken_back, picture, copy, save, use_it];
    READERS
        .iter()
        .find_map(|read| read(p, now))
        .map(|one| vec![one])
}

/// In the same words as in the editor for pictures.
fn taken_back(p: Phrase, _now: Now) -> Option<Order> {
    let is_known = p.begins("undo|redo|take back|take that back|take it back|take this back|go back|back to|return to|restore|\
        bring back|bring|get|show me|start over|start again|reset|the original|original|as it was|i want|give me|take me back to")
        && (p.begins("undo|redo|reset|start over|start again") || p.contains("original|back|was"));
    if !is_known {
        return None;
    }
    let said = editor::understand(p.said(), &editor::Seen::default());
    let editor::Said::Orders(orders) = said else {
        let mut p = p;
        let is_original = p.eat("back to the original|the original video|the original recording|as it was recorded|reset the video|\
            back to how it was recorded|back to the original recording");
        return is_original.then(|| p.over(Order::Original))?;
    };
    match orders[..] {
        [editor::Order::Undo(steps)] => Some(Order::Undo(steps)),
        [editor::Order::Redo(steps)] => Some(Order::Redo(steps)),
        // "Back to the start" is a place in a video.
        [editor::Order::Original]
            if !p.contains("start|beginning") || p.begins("start over|start again") =>
        {
            Some(Order::Original)
        }
        _ => None,
    }
}

/// "This moment as a picture", "save this frame", "a picture of 0:30".
fn picture(mut p: Phrase, now: Now) -> Option<Order> {
    const NOUN: &str = "picture|frame|image|still|snapshot|photo|screenshot|still picture|still image|single picture";
    let has_verb = p.eat("save|take|make|get|give me|copy|i want|export|keep|open|edit|grab|freeze|capture|turn|show me|edit");
    if let Some(place) = p.read(|p| {
        p.skip("the picture at|the frame at|the picture of|the frame of|the image at|what is at|the moment at");
        let place = match p.eat("it|this video") {
            true => Moment::Here,
            false => moment(p, now.seen.marks)?,
        };
        p.skip("on its own");
        p.eat("as|into").then_some(())?;
        p.skip("a|an|one|its own");
        p.eat(NOUN).then_some(())?;
        p.over(place)
    }) {
        return Some(Order::Picture(place));
    }
    if has_verb && p.eat("this moment|this second|the moment|what is here") {
        return p.over(Order::Picture(Moment::Here));
    }
    let article = p.one_of(&[("this|the current|that|the", true), ("a|one|an", false)]);
    if !p.eat(NOUN) {
        // "As a picture".
        p.eat("as a").then_some(())?;
        p.eat(NOUN).then_some(())?;
        return p.over(Order::Picture(Moment::Here));
    }
    let is_frame = p.sentence.words[p.at - 1].plain == "frame";
    if p.eat("of|at|from") {
        p.skip("the moment at");
        let place = moment(&mut p, now.seen.marks)
            .or_else(|| p.eat("this|it|that|the video").then_some(Moment::Here))?;
        return p.over(Order::Picture(place));
    }
    p.skip("here");
    let is_certain = has_verb || article == Some(true) || is_frame && p.is_alone;
    is_certain.then(|| p.over(Order::Picture(Moment::Here)))?
}

fn copy(mut p: Phrase, _now: Now) -> Option<Order> {
    p.eat("copy").then_some(())?;
    p.skip(IT);
    p.skip("to the clipboard|to clipboard|in the clipboard|into the clipboard");
    p.over(Order::Use(Use::Copy))
}

/// "Save it as a GIF at half size", "save it as lesson one", "make a GIF of it".
fn save(mut p: Phrase, now: Now) -> Option<Order> {
    let begin = p;
    let is_save = p.eat("save|safe|store|export|render");
    if !is_save {
        p.eat("make|turn|give me|create|i want|convert|as|get")
            .then_some(())?;
    }
    let mut size = p.read(size_of_a_format);
    let mut format = None;
    if let Some(found) = p
        .read(|p| p.one_of(FORMATS))
        .filter(|it| *it == Format::Gif || !is_save)
    {
        // "Make a GIF of it".
        format = Some(found);
        p.skip("of it|of this|of that|of the video|out of it|from it|out of this|from this");
    } else {
        p.skip(IT);
    }
    loop {
        if size.is_none()
            && let Some(found) = p.read(size_of_a_format).or_else(|| p.read(self::size))
        {
            size = Some(found);
        } else if format.is_none()
            && let Some(found) = p.read(|p| {
                p.skip("as|in|to|into|as a|and");
                p.one_of(FORMATS)
            })
        {
            format = Some(found);
        } else {
            break;
        }
    }
    if p.is_over() {
        let is_certain = is_save
            || format == Some(Format::Gif) && !begin.begins("as")
            || format.is_some() && begin.begins("as");
        let format = format.unwrap_or_default();
        let size = size.unwrap_or(Large::As(Size::Usual)).of(format)?;
        return is_certain.then_some(Order::Use(Use::Save(format, size)));
    }
    is_save.then_some(())?;
    p.eat("as|under the name|with the name|and call it|called|named|under|by the name of|with the title|and name it")
        .then_some(())?;
    p.skip("the name");
    name(p, now, format, size)
}

/// "A small GIF", up to the format.
fn size_of_a_format(p: &mut Phrase) -> Option<Large> {
    p.skip("a|as a");
    let size = p.one_of(&[
        ("small|smaller|little", Large::Small),
        ("medium|medium size|medium sized", Large::Medium),
        ("usual|normal", Large::As(Size::Usual)),
        ("big|large", Large::Full),
    ])?;
    let has_format = p.begins("gif|video|mp4|moving|animated|g i f");
    has_format.then_some(size)
}

/// The name can hold any word, but no second order.
fn name(p: Phrase, now: Now, format: Option<Format>, size: Option<Large>) -> Option<Order> {
    let as_format = |mut p: Phrase| {
        p.skip_and();
        p.eat("as|in|to").then_some(())?;
        let size = p.read(size_of_a_format);
        let found = p.one_of(FORMATS)?;
        let size = size.or_else(|| p.read(self::size));
        p.over((found, size))
    };
    let (end, more) = (p.at + 1..=p.end).find_map(|at| {
        let rest = p.from(at);
        let more = format.is_none().then(|| as_format(rest)).flatten();
        (rest.is_over() || more.is_some()).then_some((at, more))
    })?;
    let goes_on = |at| reads_on(p.from(at), now) || wants_more(p.from(at));
    if end - p.at > LONGEST_NAME || (p.at + 1..end).any(goes_on) {
        return None;
    }
    let name = p.until(end).said();
    let lower = name.to_ascii_lowercase();
    let (name, ending) = match () {
        () if lower.ends_with(".mp4") => (&name[..name.len() - 4], Some(Format::Mp4)),
        () if lower.ends_with(".gif") => (&name[..name.len() - 4], Some(Format::Gif)),
        () => (name, None),
    };
    let words = plain_words(name);
    let has = |known: &[&str]| words.iter().any(|word| known.contains(&&**word));
    let is_name = !has(&["desktop", "folder", "documents", "downloads", "picture"])
        && !["a copy", "copy", "a file", "a new file"].contains(&&*words.join(" "));
    let format = format
        .or(more.map(|it| it.0))
        .or(ending)
        .unwrap_or_default();
    let size = size.or(more.and_then(|it| it.1));
    let size = size.unwrap_or(Large::As(Size::Usual)).of(format)?;
    (is_name && !words.is_empty())
        .then(|| Order::Use(Use::SaveAs(name.trim().into(), format, size)))
}

/// "At half size", "in 720p", "smaller", "800 by 600".
fn size(p: &mut Phrase) -> Option<Large> {
    p.skip("and");
    p.skip("at|in|with|to");
    if let Some(size) = p.one_of(&[
        ("smaller|small|a small size|a smaller size", Large::Small),
        ("medium|medium size|a medium size", Large::Medium),
        ("full size|the full size|original size|the original size|full resolution|its full size|full quality", Large::Full),
    ]) {
        return Some(size);
    }
    if let Some(size) = p.one_of(&[
        (
            "half size|half the size|half as big|half as large",
            Size::Percent(50),
        ),
        (
            "a quarter of the size|quarter size|very small|tiny",
            Size::Percent(25),
        ),
        ("720p|720|hd|hd quality", Size::Within(1280, 720)),
        ("1080p|1080|full hd", Size::Within(1920, 1080)),
        ("480p|480", Size::Within(854, 480)),
        ("1440p|1440", Size::Within(2560, 1440)),
        ("4k|2160p", Size::Within(3840, 2160)),
    ]) {
        return Some(Large::As(size));
    }
    if let Some(found) = percent(p) {
        p.skip("size|of its size|of the size");
        return (1.0..=100.0)
            .contains(&found)
            .then(|| Large::As(Size::Percent(found.round() as u32)));
    }
    let width = count(p)?;
    p.skip("pixels");
    p.eat("by").then_some(())?;
    let height = count(p)?;
    p.skip("pixels");
    (width >= 16 && height >= 16).then_some(Large::As(Size::Within(width, height)))
}

fn use_it(mut p: Phrase, _now: Now) -> Option<Order> {
    const APP: &str = "into the app|in the app|into the app in front|in the app in front|into the other app|into my app|\
        into the app i used before|into the app from before|into the last app|there";
    if p.eat("close|close the editor|close the window|close this window") {
        p.skip(IT);
        return p.over(Order::Use(Use::Close));
    }
    // The button is called "Send". It puts the video into the app that was used before and sends nothing.
    if p.eat("insert|send") {
        p.skip(IT);
        p.skip(APP);
        return p.over(Order::Use(Use::Insert));
    }
    p.eat("put|paste").then_some(())?;
    p.eat(IT).then_some(())?;
    p.eat(APP).then_some(())?;
    p.over(Order::Use(Use::Insert))
}
