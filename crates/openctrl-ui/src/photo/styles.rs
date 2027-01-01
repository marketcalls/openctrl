//! The styles that the person keeps, in sets such as "Work colors".

use crate::photo::PhotoWindow;
use crate::photo::art::Paper;
use crate::photo::color::SWATCHES;
use crate::photo::host::KeptStyle;
use crate::photo::icon::Sign;
use crate::photo::ready::{art_of, settings_of};
use crate::photo::rows::{Choice, Press, Row, Words};
use gpui::Context;
use openctrl_core::editor::{Color, Order, OwnStyle, Tool, Which};
use openctrl_picture::{Done, Style};

/// As long as the person has not named one.
const FIRST_SET: &str = "My styles";
pub const NEW_SET: &str = "New set";

pub struct Kept {
    styles: Vec<KeptStyle>,
    /// The set that is shown. It may be a new one without any style.
    set: String,
    /// The one that was used or kept last, by its name.
    chosen: Option<String>,
}

impl Kept {
    pub fn new(styles: Vec<KeptStyle>) -> Kept {
        let set = styles.first().map(|style| style.set.clone());
        Kept {
            set: set.unwrap_or_else(|| FIRST_SET.into()),
            chosen: None,
            styles,
        }
    }

    pub fn replace(&mut self, styles: Vec<KeptStyle>) {
        self.styles = styles;
    }

    /// In the order in which they were made.
    pub fn sets(&self) -> Vec<String> {
        let mut sets: Vec<String> = Vec::new();
        for set in self
            .styles
            .iter()
            .map(|style| &style.set)
            .chain([&self.set])
        {
            if !sets.contains(set) {
                sets.push(set.clone());
            }
        }
        sets
    }

    pub fn shown_set(&self) -> Option<usize> {
        self.sets().iter().position(|set| *set == self.set)
    }

    /// Of the chosen style and of its set.
    pub fn names(&self) -> (String, String) {
        (self.chosen.clone().unwrap_or_default(), self.set.clone())
    }

    /// People do not say or type capitals the same way each time.
    fn find(&self, name: &str) -> Option<usize> {
        let same = |it: &&str| it.trim().to_lowercase() == name.trim().to_lowercase();
        let names = self.styles.iter().map(|style| style.name.as_str());
        names.enumerate().find(|(_, it)| same(it)).map(|it| it.0)
    }

    /// "Red arrow", and "Red arrow 2" if there is one already.
    fn free_name(&self, tool: Tool, style: &Style) -> String {
        let color = color_name(style.color);
        let name = match color {
            Some(color) => format!("{color} {}", tool.name().to_lowercase()),
            None => format!("My {}", tool.name().to_lowercase()),
        };
        let others = (2..).map(|number| format!("{name} {number}"));
        let mut names = std::iter::once(name.clone()).chain(others);
        names.find(|name| self.find(name).is_none()).unwrap_or(name)
    }

    pub fn rows(&self, paper: &Paper) -> Vec<Row> {
        let shown = self.styles.iter().filter(|style| style.set == self.set);
        let choices: Vec<Choice> = shown
            .map(|style| Choice {
                name: style.name.clone(),
                art: art_of(style.tool, &style.style, paper),
                press: Press::Order(Order::Style(OwnStyle::Use(style.name.clone()))),
                chosen: self.chosen.as_ref() == Some(&style.name),
                darker: false,
            })
            .collect();
        let mut rows = match choices.is_empty() {
            true => vec![Row::Note(
                "None yet. Choose a mark whose look you like, then press “Add”.",
            )],
            false => vec![Row::Ready(choices)],
        };
        rows.push(Row::Sets);
        // Names only when they are wanted: of a new set, and of the style that was just used or kept.
        let is_new = !self.styles.iter().any(|style| style.set == self.set);
        if is_new || self.chosen.is_some() {
            rows.push(Row::Words(Words::Set));
        }
        if let Some(chosen) = &self.chosen {
            rows.push(Row::Words(Words::Style));
            rows.push(Row::Do {
                sign: Sign::Less,
                label: "Forget this style",
                detail: "".into(),
                press: Press::Order(Order::Style(OwnStyle::Forget(chosen.clone()))),
            });
        }
        rows
    }
}

fn color_name(color: Color) -> Option<&'static str> {
    SWATCHES
        .iter()
        .find(|(_, it)| *it == color)
        .map(|(name, _)| *name)
}

fn none_has(name: &str) -> Done {
    Done::Not(format!("None of your styles is called “{}”.", name.trim()))
}

impl PhotoWindow {
    /// The look of the mark that is chosen, or of what the tool puts next. Without a name it gets one.
    pub fn keep_style(&mut self, name: &str) -> Done {
        let chosen = self.work.chosen().first();
        let marks = &self.work.sheet().marks;
        let mark = chosen.and_then(|id| marks.iter().find(|mark| mark.id == *id));
        let tool = mark.map_or(self.work.tool(), |mark| mark.kind.tool());
        if !tool.leaves_a_mark() && !matches!(tool, Tool::Fill | Tool::Eraser) {
            return Done::Not(
                "Choose a mark or a tool that draws first. Then its look can be kept.".into(),
            );
        }
        let mut style = self.work.style().clone();
        (style.words, style.number) = (String::new(), 1); // they belong to this one mark
        let name = match name.trim() {
            "" => self.kept.free_name(tool, &style),
            name => name.to_string(),
        };
        let new = KeptStyle {
            name: name.clone(),
            set: self.kept.set.clone(),
            tool,
            style,
        };
        let mut styles = self.kept.styles.clone();
        match self.kept.find(&name) {
            Some(place) => styles[place] = new,
            None => styles.push(new),
        }
        self.keep(styles, Some(name.clone()), format!("Kept as “{name}”"))
    }

    pub fn use_style(&mut self, name: &str) -> Done {
        let Some(place) = self.kept.find(name) else {
            return none_has(name);
        };
        let kept = self.kept.styles[place].clone();
        // A chosen mark of the same kind gets it. Otherwise the next one that is drawn.
        let marks = self.work.sheet().marks.iter();
        let chosen = self.work.chosen();
        let mut tools = marks
            .filter(|mark| chosen.contains(&mark.id))
            .map(|mark| mark.kind.tool());
        let fits = tools.next() == Some(kept.tool) && tools.all(|tool| tool == kept.tool);
        if !fits {
            self.work.carry_out(&Order::Take(kept.tool));
        }
        let done = self.work.carry_out(&Order::Set {
            which: Which::Chosen,
            settings: settings_of(&kept.style),
        });
        self.kept.set = kept.set;
        self.kept.chosen = Some(kept.name);
        done
    }

    pub fn rename_style(&mut self, from: &str, to: &str) -> Done {
        let to = to.trim();
        let Some(place) = self.kept.find(from) else {
            return none_has(from);
        };
        if to.is_empty() {
            return Done::Not("A style needs a name.".into());
        }
        if self.kept.find(to).is_some_and(|other| other != place) {
            return Done::Not(format!(
                "You have a style called “{to}” already. Choose another name."
            ));
        }
        let mut styles = self.kept.styles.clone();
        styles[place].name = to.into();
        self.keep(styles, Some(to.into()), format!("Now it is called “{to}”"))
    }

    pub fn forget_style(&mut self, name: &str) -> Done {
        let Some(place) = self.kept.find(name) else {
            return none_has(name);
        };
        let mut styles = self.kept.styles.clone();
        let old = styles.remove(place);
        self.keep(styles, None, format!("“{}” is forgotten", old.name))
    }

    pub fn rename_set(&mut self, to: &str) -> Done {
        if to.is_empty() || *to == *self.kept.set {
            return Done::Not(String::new());
        }
        let mut styles = self.kept.styles.clone();
        for style in &mut styles {
            if style.set == self.kept.set {
                style.set = to.into();
            }
        }
        let done = self.keep(
            styles,
            self.kept.chosen.clone(),
            format!("Now the set is called “{to}”"),
        );
        if matches!(done, Done::Changed(_)) {
            self.kept.set = to.into();
        }
        done
    }

    /// Only what the app could keep counts, or it would be gone at the next start.
    fn keep(&mut self, styles: Vec<KeptStyle>, chosen: Option<String>, said: String) -> Done {
        match self.host.keep_styles(&styles) {
            Ok(()) => {
                self.kept.styles = styles;
                self.kept.chosen = chosen;
                Done::Changed(said)
            }
            Err(why) => Done::Not(why),
        }
    }

    /// The last one in the menu begins a new set.
    pub fn show_set(&mut self, place: usize, cx: &mut Context<Self>) {
        let sets = self.kept.sets();
        self.kept.set = match sets.get(place) {
            Some(set) => set.clone(),
            None => {
                let mut names = (2..).map(|number| format!("{FIRST_SET} {number}"));
                names
                    .find(|name| !sets.contains(name))
                    .unwrap_or_else(|| FIRST_SET.into())
            }
        };
        self.kept.chosen = None;
        self.show_what_is_set(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(names: &[(&str, &str)]) -> Kept {
        let style = |(name, set): &(&str, &str)| KeptStyle {
            name: (*name).into(),
            set: (*set).into(),
            tool: Tool::Arrow,
            style: Style::of(Tool::Arrow),
        };
        Kept::new(names.iter().map(style).collect())
    }

    #[test]
    fn a_style_without_a_name_gets_one_that_is_free() {
        let style = Style::of(Tool::Arrow);
        assert_eq!(kept(&[]).free_name(Tool::Arrow, &style), "Red arrow");
        let some = kept(&[("red ARROW", "a"), ("Red arrow 2", "b")]);
        assert_eq!(some.free_name(Tool::Arrow, &style), "Red arrow 3");
        let odd = Style {
            color: Color(1, 2, 3),
            ..style
        };
        assert_eq!(some.free_name(Tool::Text, &odd), "My text");
    }

    #[test]
    fn each_set_shows_its_own_styles() {
        let mut kept = kept(&[("One", "Work colors"), ("Two", "Home"), ("Three", "Home")]);
        assert_eq!(kept.sets(), ["Work colors", "Home"]);
        let paper = Paper::new(false);
        let shown = |kept: &Kept| match &kept.rows(&paper)[0] {
            Row::Ready(all) => all.iter().map(|it| it.name.clone()).collect(),
            _ => Vec::new(),
        };
        assert_eq!(shown(&kept), ["One"]);
        kept.set = "Home".into();
        assert_eq!(shown(&kept), ["Two", "Three"]);
        kept.set = "Empty".into();
        assert!(shown(&kept).is_empty());
        assert_eq!(kept.shown_set(), Some(2));
    }
}
