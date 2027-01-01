//! Styles of the person with a name, such as "my red style". They belong to the person and not to one picture, so undo does not
//! touch them.

mod text;

pub use text::{read as read_styles, write as write_styles};

use super::Stop;
use super::look::{self, main_color};
use super::words::{Fits, nearly, plain, short, without_small};
use crate::mark::Style;
use openctrl_core::editor::{Setting, Tool};

/// In letters. A name has to be said.
const LONGEST_NAME: usize = 60;
/// As long as the person has not named one.
pub const FIRST_SET: &str = "My styles";

#[derive(Clone, Debug, PartialEq)]
pub struct OwnStyle {
    pub name: String,
    /// Styles that belong together, such as "Work colors".
    pub set: String,
    /// What it was made with. Other tools take over what they have, too.
    pub tool: Tool,
    /// Without the words and the number of the mark that it was taken from.
    pub style: Style,
}

impl OwnStyle {
    /// Gives this look to a mark of a tool, or to the tool itself. Words and numbers stay.
    pub fn onto(&self, style: &mut Style, tool: Tool) {
        let old = style.clone();
        if tool == self.tool {
            *style = self.style.clone();
        } else {
            let color = Setting::Color(main_color(&self.style, self.tool));
            look::apply(style, tool, &[color]);
            style.shadow = self.style.shadow;
            style.line = self.style.line;
            if is_line(tool) && is_line(self.tool) {
                style.width = self.style.width;
            }
            if has_letters(tool) && has_letters(self.tool) {
                style.font.clone_from(&self.style.font);
                style.bold = self.style.bold;
                style.italic = self.style.italic;
                style.underlined = self.style.underlined;
                style.align = self.style.align;
                style.line_space = self.style.line_space;
            }
            if look::fits(
                tool,
                &Setting::SeeThrough(openctrl_core::editor::Amount::To(0.0)),
            ) {
                style.see_through = self.style.see_through;
            }
        }
        style.words = old.words;
        style.number = old.number;
        look::limited(style, tool);
    }
}

fn is_line(tool: Tool) -> bool {
    matches!(tool, Tool::Arrow | Tool::Line | Tool::Pen)
}

fn has_letters(tool: Tool) -> bool {
    matches!(tool, Tool::Text | Tool::Bubble)
}

/// Those that only change the picture have one, too.
fn has_a_look(tool: Tool) -> bool {
    tool.leaves_a_mark() || matches!(tool, Tool::Fill | Tool::Eraser)
}

#[derive(Clone)]
pub struct OwnStyles {
    all: Vec<OwnStyle>,
    /// Where new ones go.
    set: String,
}

impl Default for OwnStyles {
    fn default() -> OwnStyles {
        OwnStyles {
            all: Vec::new(),
            set: FIRST_SET.into(),
        }
    }
}

impl OwnStyles {
    pub fn all(&self) -> &[OwnStyle] {
        &self.all
    }

    pub fn know(&mut self, all: Vec<OwnStyle>) {
        self.all = all;
    }

    pub fn keep_in(&mut self, set: &str) {
        self.set = cleaned(set).unwrap_or_else(|_| FIRST_SET.into());
    }

    pub fn keep(&mut self, name: &str, tool: Tool, style: &Style) -> Result<String, Stop> {
        let name = cleaned(name)?;
        if !has_a_look(tool) {
            let words = "Choose a mark whose look you want to keep, or take a tool first.";
            return Err(Stop::Not(words.into()));
        }
        let style = Style {
            words: String::new(),
            number: 1,
            ..style.clone()
        };
        let new = OwnStyle {
            name: name.clone(),
            set: self.set.clone(),
            tool,
            style,
        };
        let words = plain(&name);
        match self.all.iter_mut().find(|it| plain(&it.name) == words) {
            Some(old) => {
                *old = new;
                Ok(format!(
                    "Style {name} has this look from now on, instead of its old one"
                ))
            }
            None => {
                self.all.push(new);
                Ok(format!("Style {name} is kept"))
            }
        }
    }

    /// The one that is meant, also with "my" and "style" around it.
    pub fn named(&self, name: &str) -> Result<&OwnStyle, Stop> {
        self.place(name).map(|at| &self.all[at])
    }

    fn place(&self, name: &str) -> Result<usize, Stop> {
        let (all, some) = (plain(name), without_small(&plain(name)));
        let steps: [Fits; 4] = [
            &|it| it == all,
            &|it| without_small(it) == some,
            &|it| without_small(it).starts_with(&some),
            &|it| nearly(&some, &without_small(it)),
        ];
        let place = steps.iter().find_map(|fits| {
            self.all
                .iter()
                .position(|own| !all.is_empty() && fits(&plain(&own.name)))
        });
        place.ok_or_else(|| {
            let name = short(name);
            let names: Vec<&str> = self.all.iter().map(|own| own.name.as_str()).collect();
            Stop::Not(if names.is_empty() {
                format!("There is no style {name} yet. Say: keep this style as {name}.")
            } else {
                format!("There is no style {name}. You have {}.", names.join(", "))
            })
        })
    }

    pub fn rename(&mut self, old: &str, new: &str) -> Result<String, Stop> {
        let place = self.place(old)?;
        let new = cleaned(new)?;
        let words = plain(&new);
        let is_taken = |(at, own): (usize, &OwnStyle)| at != place && plain(&own.name) == words;
        if self.all.iter().enumerate().any(is_taken) {
            return Err(Stop::Not(format!("There is a style {new} already.")));
        }
        let old = std::mem::replace(&mut self.all[place].name, new.clone());
        Ok(format!("Style {old} is called {new} now"))
    }

    pub fn forget(&mut self, name: &str) -> Result<String, Stop> {
        let old = self.all.remove(self.place(name)?);
        Ok(format!("Style {} is deleted", old.name))
    }

    /// Another name for a whole set.
    pub fn rename_set(&mut self, old: &str, new: &str) -> Result<String, Stop> {
        let new = cleaned(new)?;
        for own in self.all.iter_mut().filter(|own| own.set == old) {
            own.set.clone_from(&new);
        }
        if self.set == old {
            self.set.clone_from(&new);
        }
        Ok(format!("The set {} is called {new} now", short(old)))
    }
}

fn cleaned(name: &str) -> Result<String, Stop> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if plain(&name).is_empty() {
        return Err(Stop::Not("Say a name for the style.".into()));
    }
    if name.chars().count() > LONGEST_NAME {
        return Err(Stop::Not("Say a shorter name for the style.".into()));
    }
    Ok(name)
}
