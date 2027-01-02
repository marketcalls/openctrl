//! How an AI writes the slides of a presentation and what becomes different on them. Their limits are in [`crate::slides`], and who
//! goes over one hears which one it is and what to do.

#[cfg(test)]
mod tests;

use super::Parts;
use crate::screen::visible;
use crate::slides::{
    Change, Changes, Column, Field, LONGEST_LINE, LONGEST_NAME, LONGEST_NOTES, Look, MOST_AT_ONCE,
    MOST_CELLS, MOST_CHANGES, MOST_POINTS, MOST_ROWS, Number, Order, Picture, Portion, Size, Slide,
    without_ending,
};
use serde_json::{Map, Value, json};

/// openctrl offers them only where it can write such a file.
pub(super) const STEPS: [&str; 3] = ["make_slides", "change_slides", "read_slides"];

const NEWEST: &str = "newest";
/// Not an empty word, because not every service takes one in a list to choose from.
const NO_PICTURE: &str = "none";
const KINDS: [&str; 4] = ["change", "add_after", "remove", "move_after"];

/// What a part of one of these steps looks like. Nothing for a part of another step, and for a plain text. `has_pictures` if the one who
/// reads this may put a picture of the person on a slide.
pub(super) fn kind(step: &str, part: &str, has_pictures: bool) -> Option<Value> {
    if !STEPS.contains(&step) {
        return None;
    }
    Some(match part {
        "slides" => json!({"type": "array", "items": slide(true, has_pictures)}),
        "look" => {
            json!({"type": "string", "enum": Look::ALL.map(Look::word), "description": Look::ABOUT})
        }
        "app" => json!({"type": "string", "description": "Only if the person named one."}),
        "more" => {
            json!({"type": "boolean", "description": "True if the next slides come in another step."})
        }
        "changes" => changes(has_pictures),
        "save_as" => json!({
            "type": "string",
            "description": "Only if the old file is to stay as it is: the name of a new one with these changes. Without it, the \
                            old one is written over.",
        }),
        "stays_closed" => {
            json!({"type": "boolean", "description": "True only if the person does not want it opened."})
        }
        _ => return None,
    })
}

fn changes(has_pictures: bool) -> Value {
    json!({
        "type": "array",
        "description": format!(
            "Every number of a slide is the one from before this step, whatever stands before it in the list. At most {MOST_AT_ONCE} of \
             add_after in one step."
        ),
        "items": {
            "type": "object",
            "properties": {
                "slide": {"type": "integer"},
                "what": {"type": "string", "enum": KINDS},
                "to": {
                    "type": "integer",
                    "description": "For move_after, the slide that it goes behind. Here and in add_after, 0 is the very beginning.",
                },
                "with": slide(false, has_pictures),
            },
            "required": ["slide", "what"],
            "additionalProperties": false,
        },
    })
}

/// It goes along with every request, and twice. So only the first one `explains` its parts.
fn slide(explains: bool, has_pictures: bool) -> Value {
    let about = |mut kind: Value, about: String| {
        if explains {
            kind["description"] = about.into();
        }
        kind
    };
    let text = || json!({"type": "string"});
    let texts = || json!({"type": "array", "items": {"type": "string"}});
    let size = || json!({"type": "string", "enum": Size::ALL.map(Size::word)});
    let both = |one: (&str, Value), other: (&str, Value)| {
        json!({
            "type": "object",
            "properties": {one.0: one.1, other.0: other.1},
            "required": [one.0, other.0],
            "additionalProperties": false,
        })
    };
    let columns = json!({"type": "array", "items": both(("title", text()), ("points", texts()))});
    let number = both(("value", text()), ("about", text()));
    let table = json!({"type": "array", "items": texts()});
    let (pictures, about_picture) = match has_pictures {
        true => (
            vec![NEWEST, NO_PICTURE],
            "The one last made or opened in openctrl. Only beside a title and points.",
        ),
        false => (
            vec![NO_PICTURE],
            "Takes the picture away that the person has put there.",
        ),
    };
    let picture = json!({"type": "string", "enum": pictures});
    let one = json!({
        "type": "object",
        "properties": {
            "title": text(),
            "under": about(text(), "The line below the title.".into()),
            "points": about(texts(), format!("At most {MOST_POINTS}.")),
            "columns": about(columns, "2 or 3.".into()),
            "number": about(number, "One big number, such as 71 %.".into()),
            "table": about(
                table,
                format!("At most {MOST_ROWS} rows of {MOST_CELLS} cells. The first row is the head."),
            ),
            "picture": about(picture, about_picture.into()),
            "notes": about(text(), format!("For the speaker, at most {LONGEST_NOTES} letters.")),
            "title_size": size(),
            "text_size": size(),
        },
        "additionalProperties": false,
    });
    let limits = format!(
        "At most one of points, columns, number and table. Texts have at most {LONGEST_LINE} letters."
    );
    about(one, limits)
}

/// Why these parts of a step say nothing that can be done. Nothing if they do.
pub(super) fn why_not(name: &str, mut parts: Parts) -> Option<String> {
    read(name, &mut parts).err()
}

/// An error is a whole sentence for the AI, with what it can do instead.
pub(super) fn read(name: &str, parts: &mut Parts) -> Result<Order, String> {
    Ok(match name {
        "make_slides" => Order::Make(portion(&mut parts.0)?),
        "change_slides" => Order::Change(Changes {
            name: called(&mut parts.0)?,
            save_as: name_of(&mut parts.0, "save_as")?,
            stays_closed: yes_or_no(&mut parts.0, "stays_closed")?,
            all: all_changes(parts.0.remove("changes"))?,
        }),
        "read_slides" => Order::Read {
            name: called(&mut parts.0)?,
        },
        _ => return Err("This step is none for presentations.".into()),
    })
}

type Object = Map<String, Value>;

fn portion(parts: &mut Object) -> Result<Portion, String> {
    let name = called(parts)?.ok_or("\"make_slides\" needs \"name\", what it is called.")?;
    let all = list(parts.remove("slides"), "slides")?;
    if all.is_empty() || all.len() > MOST_AT_ONCE {
        return Err(format!(
            "One step takes 1 to {MOST_AT_ONCE} slides, and here it is {}. For more, set \"more\" to true and send the next ones in \
             another step with the same \"name\".",
            all.len()
        ));
    }
    let slide =
        |(number, it)| whole_slide(it).map_err(|why| format!("Slide {number} of this step: {why}"));
    Ok(Portion {
        name,
        slides: (1..).zip(all).map(slide).collect::<Result<_, _>>()?,
        look: match line(parts.remove("look"), "look")? {
            word if word.is_empty() => None,
            word => Some(one_of(&Look::ALL, Look::word, &word, "look")?),
        },
        app: Some(line(parts.remove("app"), "app")?).filter(|it| !it.is_empty()),
        more: yes_or_no(parts, "more")?,
        stays_closed: yes_or_no(parts, "stays_closed")?,
    })
}

fn yes_or_no(parts: &mut Object, name: &str) -> Result<bool, String> {
    match parts.remove(name) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(it)) => Ok(it),
        Some(_) => Err(format!("\"{name}\" has to be true or false.")),
    }
}

fn all_changes(value: Option<Value>) -> Result<Vec<Change>, String> {
    let all = list(value, "changes")?;
    if all.is_empty() {
        return Err("\"changes\" is empty. It needs at least one change.".into());
    }
    if all.len() > MOST_CHANGES {
        return Err(format!(
            "One step makes at most {MOST_CHANGES} changes, and here it is {}. Send the others in another step.",
            all.len()
        ));
    }
    let change =
        |(number, it)| change(it).map_err(|why| format!("Change {number} of this step: {why}"));
    let all: Vec<Change> = (1..).zip(all).map(change).collect::<Result<_, _>>()?;
    let adds = |it: &&Change| matches!(it, Change::AddAfter { .. });
    match all.iter().filter(adds).count() {
        many if many > MOST_AT_ONCE => Err(format!(
            "One step adds at most {MOST_AT_ONCE} slides, and here it is {many}. Send the others in another step."
        )),
        _ => Ok(all),
    }
}

fn whole_slide(value: Value) -> Result<Slide, String> {
    let slide = Slide::default().with(fields(value)?);
    slide.goes_together().map(|()| slide)
}

/// What the presentation is called. Nothing if it is not said.
fn called(parts: &mut Object) -> Result<Option<String>, String> {
    name_of(parts, "name")
}

fn name_of(parts: &mut Object, part: &str) -> Result<Option<String>, String> {
    let name = line(parts.remove(part), part)?;
    let name = without_ending(&name);
    match name.chars().count() {
        0 => Ok(None),
        many if many > LONGEST_NAME => Err(format!(
            "\"{part}\" has {many} letters, and at most {LONGEST_NAME} fit. Make it shorter."
        )),
        _ => Ok(Some(name.to_owned())),
    }
}

fn change(value: Value) -> Result<Change, String> {
    let mut parts = object(value, "a change")?;
    let slide =
        whole(&mut parts, "slide")?.ok_or("it needs \"slide\", the number of the slide.")?;
    let what = line(parts.remove("what"), "what")?;
    let to = whole(&mut parts, "to")?;
    let with = match parts.remove("with") {
        Some(with) => fields(with)?,
        None => Vec::new(),
    };
    if let Some(other) = parts.keys().next() {
        return Err(format!("it has no \"{}\".", visible(other)));
    }
    let takes_with = matches!(&*what, "change" | "add_after");
    match (&*what, to) {
        (_, Some(_)) if what != "move_after" => {
            Err("only \"move_after\" has \"to\".".into())
        }
        _ if takes_with && with.is_empty() => Err(format!(
            "\"{what}\" needs \"with\", and in it what stands on the slide."
        )),
        _ if !takes_with && !with.is_empty() => Err(
            "only \"change\" and \"add_after\" have \"with\".".into(),
        ),
        ("change", _) => Ok(Change::Edit { slide, with }),
        ("add_after", _) => {
            let new = Slide::default().with(with);
            new.goes_together()?;
            Ok(Change::AddAfter {
                slide,
                new: Box::new(new),
            })
        }
        ("remove", _) => Ok(Change::Remove { slide }),
        ("move_after", Some(to)) => Ok(Change::MoveAfter { slide, to }),
        ("move_after", None) => Err(
            "\"move_after\" needs \"to\", the number of the slide that it goes behind, or 0 for the very beginning.".into(),
        ),
        _ => Err(format!("\"what\" has to be {}.", KINDS.join(", "))),
    }
}

/// What is given of a slide, each of it small enough.
fn fields(value: Value) -> Result<Vec<Field>, String> {
    let all = object(value, "a slide")?;
    let field = |(name, value): (String, Value)| {
        let field = field(&name, value)?;
        field.fits().map(|()| field)
    };
    all.into_iter().map(field).collect()
}

fn field(name: &str, value: Value) -> Result<Field, String> {
    let value = Some(value);
    let size = |value| match line(value, name)? {
        word if word.is_empty() => Ok(Size::Normal),
        word => one_of(&Size::ALL, Size::word, &word, name),
    };
    Ok(match name {
        "title" => Field::Title(line(value, name)?),
        "under" => Field::Under(line(value, name)?),
        "points" => Field::Points(points(value)?),
        "columns" => {
            let column = |value| {
                let mut parts = object(value, "a column")?;
                let title = line(parts.remove("title"), "title")?;
                let points = points(parts.remove("points"))?;
                nothing_else(&parts, "a column")?;
                Ok::<_, String>(Column { title, points })
            };
            let all = list(value, name)?.into_iter().map(column);
            Field::Columns(all.collect::<Result<_, _>>()?)
        }
        "number" => Field::Number(number(value)?),
        "table" => {
            let row = |row| {
                list(Some(row), "a row of the table")?
                    .into_iter()
                    .map(cell)
                    .collect()
            };
            let rows = list(value, name)?.into_iter().map(row);
            Field::Table(rows.collect::<Result<_, _>>()?)
        }
        "picture" => Field::Picture(match &*line(value, name)? {
            NEWEST => Some(Picture::Newest),
            NO_PICTURE | "" => None,
            _ => {
                return Err(format!(
                    "\"picture\" can only be \"{NEWEST}\", or \"{NO_PICTURE}\" to take one away. Leave it out to keep the one that is there."
                ));
            }
        }),
        "notes" => Field::Notes(notes(value)?),
        "title_size" => Field::TitleSize(size(value)?),
        "text_size" => Field::TextSize(size(value)?),
        _ => return Err(format!("a slide has no \"{}\".", visible(name))),
    })
}

/// An empty one is left out. Many an AI ends a list with one.
fn points(value: Option<Value>) -> Result<Vec<String>, String> {
    let all = list(value, "points")?
        .into_iter()
        .map(|it| line(Some(it), "a point"));
    let all: Vec<_> = all.collect::<Result<_, _>>()?;
    Ok(all.into_iter().filter(|it| !it.is_empty()).collect())
}

fn number(value: Option<Value>) -> Result<Option<Number>, String> {
    let mut parts = object(value.unwrap_or_default(), "the number")?;
    let value = line(parts.remove("value"), "value")?;
    let about = line(parts.remove("about"), "about")?;
    nothing_else(&parts, "the number")?;
    match (value.is_empty(), about.is_empty()) {
        (true, true) => Ok(None),
        (true, false) => Err("the number needs \"value\", such as 71 %.".into()),
        (false, _) => Ok(Some(Number { value, about })),
    }
}

/// An empty one is fine. It keeps its place in the row.
fn cell(value: Value) -> Result<String, String> {
    line(
        Some(value).filter(|it| !it.is_null()),
        "a cell of the table",
    )
}

fn notes(value: Option<Value>) -> Result<String, String> {
    let text = text(value, "notes")?;
    let lines: Vec<_> = text.lines().map(visible).collect();
    Ok(lines.join("\n").trim().to_owned())
}

/// As it is seen, and in one line. Empty if there is none.
fn line(value: Option<Value>, what: &str) -> Result<String, String> {
    text(value, what).map(|text| visible(&text))
}

/// A number in the place of a text says what it is, as in most tables.
fn text(value: Option<Value>, what: &str) -> Result<String, String> {
    match value {
        None => Ok(String::new()),
        Some(Value::String(text)) => Ok(text),
        Some(Value::Number(number)) => Ok(number.to_string()),
        Some(_) => Err(format!("{} has to be a text.", named(what))),
    }
}

fn list(value: Option<Value>, what: &str) -> Result<Vec<Value>, String> {
    match value {
        None => Ok(Vec::new()),
        Some(Value::Array(all)) => Ok(all),
        Some(_) => Err(format!("{} has to be a list.", named(what))),
    }
}

/// Without what is `null`, because some models write that for a part that they leave out.
fn object(value: Value, what: &str) -> Result<Object, String> {
    let Value::Object(mut parts) = value else {
        return Err(format!("{what} has to be an object with its parts."));
    };
    parts.retain(|_, value| !value.is_null());
    Ok(parts)
}

fn whole(parts: &mut Object, name: &str) -> Result<Option<usize>, String> {
    let Some(value) = parts.remove(name) else {
        return Ok(None);
    };
    let number = value.as_u64().and_then(|it| usize::try_from(it).ok());
    let number = number.ok_or_else(|| format!("\"{name}\" has to be a whole number, from 0 on."));
    number.map(Some)
}

fn nothing_else(parts: &Object, what: &str) -> Result<(), String> {
    match parts.keys().next() {
        Some(other) => Err(format!("{what} has no \"{}\".", visible(other))),
        None => Ok(()),
    }
}

fn one_of<T: Copy>(
    all: &[T],
    word: fn(T) -> &'static str,
    said: &str,
    name: &str,
) -> Result<T, String> {
    let found = all.iter().copied().find(|it| word(*it) == said);
    found.ok_or_else(|| {
        let all: Vec<_> = all.iter().map(|it| word(*it)).collect();
        format!("\"{name}\" has to be {}.", all.join(", "))
    })
}

/// The name of a part stands in quotes, and words do not.
fn named(what: &str) -> String {
    match what.contains(' ') {
        true => what.into(),
        false => format!("\"{what}\""),
    }
}
