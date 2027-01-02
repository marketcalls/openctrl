//! Orders that no mark and no effect is needed for: taking back, copying and saving, zooming, the grid, and own styles.

use super::amount::{count, number, percent, steps, times};
use super::open::title;
use super::phrase::Phrase;
use super::picture::PICTURE;
use crate::editor::{Amount, Format, Order, OwnStyle, Use};
use crate::spoken::plain_words;

pub(super) fn read(p: Phrase) -> Option<Vec<Order>> {
    const READERS: [fn(Phrase) -> Option<Order>; 9] = [
        undo, redo, original, copy, save, use_it, view, switches, style,
    ];
    READERS.iter().find_map(|read| read(p)).map(|one| vec![one])
}

/// "Undo", "take that back", "undo the last three things".
fn undo(mut p: Phrase) -> Option<Order> {
    let known =
        "undo|take back|take that back|take it back|take this back|go back a step|go back one step";
    let is_certain = p.eat(known);
    // Without a number, "go back" is for the page in a browser.
    if !is_certain && !p.eat("go back") {
        return None;
    }
    let many = how_often(&mut p);
    (is_certain || many > 1).then(|| p.over(Order::Undo(many)))?
}

fn redo(mut p: Phrase) -> Option<Order> {
    p.eat("redo|undo the undo").then_some(())?;
    let many = how_often(&mut p);
    p.over(Order::Redo(many))
}

/// "Twice", "three times", "the last two changes", "it". Once if nothing is said.
fn how_often(p: &mut Phrase) -> usize {
    const MOST: u32 = 100;
    let many = p.read(|p| {
        if p.eat("twice|two times") {
            return Some(2);
        }
        let is_last = p.eat("the last|my last|last");
        let many = count(p).filter(|it| *it <= MOST)?;
        let is_named = p.eat("times|steps|step|things|changes|ones|orders");
        (is_last || is_named).then_some(many)
    });
    if let Some(many) = many {
        return usize::try_from(many).unwrap_or(1);
    }
    p.skip("that|it|this|the last one|the last change|the last thing|the last step|last|my last change|one step|the last|\
        a step|what i did");
    1
}

fn original(mut p: Phrase) -> Option<Order> {
    const ORIGINAL: &str = "the original|original|the original picture|how it was|as it was|the start|the beginning|\
        the way it was|the picture as it was|the original one|as it was taken|how it was before|as it was before|\
        the original back|the original picture back";
    if p.eat("start over|start again|reset|reset it|reset the picture|reset everything|undo everything|undo all|undo it all") {
        return p.over(Order::Original);
    }
    if p.eat("the original|original|as it was taken") {
        return p.over(Order::Original);
    }
    p.eat("back to|go back to|return to|restore|bring back|bring|get|show me|take me back to|i want|give me")
        .then_some(())?;
    p.eat(ORIGINAL).then_some(())?;
    p.over(Order::Original)
}

/// The finished picture, by any name that is no mark.
fn it(p: &mut Phrase) -> bool {
    p.eat(PICTURE) || p.eat("it|this|that|everything|all of it|the result|the finished picture")
}

fn copy(mut p: Phrase) -> Option<Order> {
    const WORDS: &str = "the words|the text|all words|all the words|all the text|all text|only the words|only the text|\
        the words in it|the text in it|the words of the picture|the text of the picture|the words in the picture|\
        the text in the picture|text from the picture|the text from the picture";
    if p.eat("copy|take|get|put") {
        let verb = p.sentence.words[p.at - 1].plain.as_str();
        let is_copied = verb == "copy";
        let found = match () {
            // "Take the text" is about the tool.
            () if (is_copied || !p.begins("the text")) && p.eat(WORDS) => Use::CopyWords,
            () if it(&mut p) || is_copied => Use::Copy,
            () => return None,
        };
        let has_place = p.eat(
            "to the clipboard|into the clipboard|in the clipboard|on the clipboard|to clipboard",
        );
        let is_clear = is_copied || has_place || verb == "take" && found == Use::CopyWords;
        return is_clear.then(|| p.over(Order::Use(found)))?;
    }
    None
}

const FORMATS: &[(&str, Format)] = &[
    ("png|a png|png file|a png file|p n g", Format::Png),
    (
        "jpeg|jpg|a jpeg|a jpg|jpeg file|a jpeg file|jpg file|a jpg file|j p g|j peg",
        Format::Jpeg,
    ),
    ("pdf|a pdf|pdf file|a pdf file|p d f", Format::Pdf),
];

/// "Save it", "save it as invoice march as a pdf", "save as pdf with the name invoice".
fn save(mut p: Phrase) -> Option<Order> {
    p.eat("save|safe|store").then_some(())?;
    if !it(&mut p) {
        p.skip("a copy");
    }
    let named = "as|under the name|with the name|and call it|called|named|under|by the name of|with the title|and name it";
    let mut format = None;
    if let Some(found) = p.read(|p| {
        p.skip("as|in|to");
        p.one_of(FORMATS)
    }) {
        format = Some(found);
    }
    if p.is_over() {
        return Some(Order::Use(Use::Save(format)));
    }
    p.eat(named).then_some(())?;
    p.skip("the name");
    // "Save this as my style warning" is no picture.
    if p.begins("my") && p.contains("style") {
        return None;
    }
    let as_format = |mut p: Phrase| {
        p.skip_and();
        p.eat("as|in|to").then_some(())?;
        let found = p.one_of(FORMATS)?;
        p.over(found)
    };
    let ends = |rest: Phrase| rest.is_over() || format.is_none() && as_format(rest).is_some();
    let name = title(&mut p, &ends)?;
    let format = format.or_else(|| as_format(p));
    let (name, ending) = without_ending(name);
    // "Save it as a copy" says nothing about its name, and a folder is for somebody who knows the computer.
    let words = plain_words(name);
    let has = |known: &[&str]| words.iter().any(|word| known.contains(&&**word));
    let is_name = !has(&["desktop", "folder", "documents", "downloads"])
        && !["a copy", "copy", "a file", "a picture", "a new file"].contains(&&*words.join(" "));
    (is_name && !words.is_empty()).then(|| Order::Use(Use::SaveAs(name.into(), format.or(ending))))
}

/// "Invoice.pdf" says both.
fn without_ending(name: &str) -> (&str, Option<Format>) {
    let endings = [
        (".png", Format::Png),
        (".jpg", Format::Jpeg),
        (".jpeg", Format::Jpeg),
        (".pdf", Format::Pdf),
    ];
    let found = endings.into_iter().find_map(|(ending, format)| {
        let at = name.len().checked_sub(ending.len())?;
        let is_it = name.get(at..)?.eq_ignore_ascii_case(ending);
        is_it.then(|| (name[..at].trim_end(), Some(format)))
    });
    found.unwrap_or((name, None))
}

fn use_it(mut p: Phrase) -> Option<Order> {
    if p.eat("print") {
        it(&mut p);
        return p.over(Order::Use(Use::Print));
    }
    if p.eat("close") {
        p.skip("the editor|it|this|this window|the window|the picture|this picture|editor");
        return p.over(Order::Use(Use::Close));
    }
    if p.eat("insert") {
        it(&mut p);
        p.skip(
            "there|into the app|in the app|into the app in front|into the other app|into my app",
        );
        return p.over(Order::Use(Use::Insert));
    }
    p.eat("put|paste").then_some(())?;
    it(&mut p).then_some(())?;
    p.eat(
        "into the app|in the app|into the app in front|in the app in front|into the other app|into the app i used before|\
         into the app from before|into the last app",
    )
    .then_some(())?;
    p.over(Order::Use(Use::Insert))
}

/// What comes after "zoom": "in", "out two steps". Less than nothing goes back. Also for the timeline of a video.
pub(crate) fn closer(p: &mut Phrase) -> Option<f32> {
    let before = steps(p);
    let way = p.one_of(&[("in|closer", 1.0), ("out", -1.0)])?;
    let many = before.or_else(|| steps(p)).unwrap_or(1.0);
    Some(many * way)
}

/// Zooming changes nothing about the picture.
fn view(mut p: Phrase) -> Option<Order> {
    const FIT: &str = "show the whole picture|show all of it|show everything|fit|fit it|fit the picture|fit it to the window|\
        show the picture as a whole|show me the whole picture|fit to the window|fit to window|zoom to fit|zoom out completely|\
        zoom out all the way|show all of the picture";
    if p.eat(FIT) {
        return p.over(Order::Zoom(None));
    }
    // The last ones press a key for a page everywhere else.
    const AS_IT_IS: &str = "actual size|real size|show the actual size|show it in its real size|zoom to the actual size|\
        show the real size|normal size|normal size again|back to normal size|back to the normal size|go back to normal size|\
        go back to the normal size|zoom back to normal|reset the zoom|reset zoom|reset the zoom level";
    if p.eat(AS_IT_IS) {
        return p.over(Order::Zoom(Some(Amount::To(1.0))));
    }
    p.eat("zoom|zoom the picture|zoom it").then_some(())?;
    if let Some(steps) = p.read(closer) {
        return p.over(Order::Zoom(Some(Amount::Steps(steps))));
    }
    p.skip("to|at");
    // "Zoom to 50" means percent, because nobody wants to see something 50 times as big.
    let bare = |p: &mut Phrase| p.read(|p| number(p).filter(|it| *it >= 10.0 && p.is_over()));
    let found = percent(&mut p)
        .or_else(|| bare(&mut p))
        .map(|it| it / 100.0)
        .or_else(|| times(&mut p))?;
    (found > 0.0).then(|| p.over(Order::Zoom(Some(Amount::To(found)))))?
}

/// The grid and the snapping, each on or off.
fn switches(mut p: Phrase) -> Option<Order> {
    const ON: &str = "turn on|switch on|show|show me|enable|activate|use|put on|i want|with";
    const OFF: &str =
        "turn off|switch off|hide|disable|stop|no|without|remove|deactivate|take away|dont|do not";
    let before = p.one_of(&[(ON, true), (OFF, false)]);
    let is_turned = before.is_none() && p.eat("turn|switch");
    p.skip("the|a");
    let is_grid = p.eat("grid|grid lines|gridlines");
    if !is_grid {
        p.eat("snapping|snap|snap to edges|snapping to edges|snap to the edges|snap to edges and centers|snap to things")
            .then_some(())?;
    }
    let behind = p.one_of(&[("on|on again", true), ("off|away|off again", false)]);
    let on = match (before, behind) {
        (Some(before), None) => before,
        (None, Some(behind)) => behind,
        (None, None) if !is_turned => true,
        _ => return None,
    };
    p.over(if is_grid {
        Order::Grid(on)
    } else {
        Order::Snap(on)
    })
}

/// "Use my red style", "keep this as my red style", "rename my red style to warning".
fn style(p: Phrase) -> Option<Order> {
    // A name can have any words, so looking for one in every sentence would take most of the time.
    p.contains("style").then_some(())?;
    use_style(p)
        .or_else(|| keep_style(p))
        .or_else(|| rename_style(p))
        .or_else(|| forget_style(p))
}

/// The name as the person has written it, if there is such a style.
fn known(p: Phrase, said: &str) -> Option<String> {
    let plain = |name: &str| {
        let name = name.to_lowercase();
        let name = name.trim();
        name.strip_suffix(" style").unwrap_or(name).to_string()
    };
    let mut styles = p.sentence.seen.styles.iter();
    styles.find(|it| plain(it) == plain(said)).cloned()
}

/// "My red style", "the red style", "my style called red". The name is what stands between the two words.
fn called<'a>(p: &mut Phrase<'a>, ends: &dyn Fn(Phrase) -> bool) -> Option<(&'a str, bool)> {
    let is_own = p.eat("my");
    if !is_own {
        p.skip("the|a|an|this");
    }
    if p.eat("style called|style named|style") {
        let name = title(p, ends)?;
        return Some((name, true));
    }
    let name = title(p, &|mut rest| rest.eat("style") && ends(rest))?;
    p.eat("style");
    Some((name, is_own))
}

fn use_style(mut p: Phrase) -> Option<Order> {
    let has_verb = p.eat("use|apply|take|with|in|put it in|make it in|switch to|give it");
    let (name, is_own) = called(&mut p, &|rest| rest.is_over())?;
    let found = known(p, name);
    // "Use a friendlier style" is no name, but "use my red style" is one even if it was forgotten.
    let is_clear = found.is_some() || is_own && has_verb;
    is_clear.then(|| Order::Style(OwnStyle::Use(found.unwrap_or_else(|| name.into()))))
}

fn keep_style(mut p: Phrase) -> Option<Order> {
    let is_over = |rest: Phrase| rest.is_over();
    let is_file =
        p.begins("save|store") && !p.begins("save this style|save the style|store this style");
    if p.eat("keep|save|remember|add|store") {
        p.eat("this style|the style|it|this|that|this look|these settings|the settings")
            .then_some(())?;
        p.eat("as").then_some(())?;
        let rest = p;
        let found = called(&mut p, &is_over).filter(|(_, is_own)| *is_own || !is_file);
        let found = found.map(|(name, _)| name);
        let has_style = p.sentence.words[..rest.at]
            .iter()
            .any(|word| word.plain == "style");
        let found = found.or_else(|| {
            p = rest;
            // "Save it as red" is the name of a file.
            has_style.then(|| title(&mut p, &is_over))?
        })?;
        return Some(Order::KeepStyle(found.into()));
    }
    p.eat("call this style|name this style|call the style")
        .then_some(())?;
    Some(Order::KeepStyle(title(&mut p, &is_over)?.into()))
}

fn rename_style(mut p: Phrase) -> Option<Order> {
    p.eat("rename|call").then_some(())?;
    let (old, _) = called(&mut p, &|rest| rest.begins("to|into|as"))?;
    p.eat("to|into|as");
    let new = title(&mut p, &|rest| rest.is_over())?;
    let old = known(p, old).unwrap_or_else(|| old.into());
    Some(Order::Style(OwnStyle::Rename(old, new.into())))
}

fn forget_style(mut p: Phrase) -> Option<Order> {
    p.eat("forget|delete|remove|throw away").then_some(())?;
    let (name, is_own) = called(&mut p, &|rest| rest.is_over())?;
    let found = known(p, name);
    let is_clear = found.is_some() || is_own;
    is_clear.then(|| Order::Style(OwnStyle::Forget(found.unwrap_or_else(|| name.into()))))
}
