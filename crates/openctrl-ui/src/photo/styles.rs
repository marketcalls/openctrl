//! The styles that the person keeps, in sets such as "Work colors". The editor has them and does what is ordered. The window shows
//! them, and gives them to the app to keep.

use crate::photo::PhotoWindow;
use crate::photo::art::Paper;
use crate::photo::color::SWATCHES;
use crate::photo::host::KeptStyle;
use crate::photo::icon::Sign;
use crate::photo::ready::art_of;
use crate::photo::rows::{Choice, Press, Row, Words};
use gpui::Context;
use openctrl_core::editor::{Color, Order, OwnStyle, Tool};
use openctrl_picture::{Done, FIRST_SET, main_color};

pub const NEW_SET: &str = "New set";

/// What the window shows of the styles.
pub struct Kept {
    /// It may be a new one without any style.
    set: String,
    /// The one that was used or kept last, by its name.
    chosen: Option<String>,
}

impl Kept {
    pub fn new(styles: &[KeptStyle]) -> Kept {
        let set = styles.first().map(|style| style.set.clone());
        Kept {
            set: set.unwrap_or_else(|| FIRST_SET.into()),
            chosen: None,
        }
    }

    /// They were read, or they have changed. Nobody has to look for their styles in an empty set.
    pub fn follow(&mut self, styles: &[KeptStyle]) {
        let is_empty = styles.iter().all(|style| style.set != self.set);
        if self.set == FIRST_SET && is_empty {
            *self = Kept::new(styles);
        }
    }

    /// In the order in which they were made, with the one that is shown.
    pub fn sets(&self, styles: &[KeptStyle]) -> Vec<String> {
        let mut sets: Vec<String> = Vec::new();
        for set in styles.iter().map(|style| &style.set).chain([&self.set]) {
            if !sets.contains(set) {
                sets.push(set.clone());
            }
        }
        sets
    }

    /// Of the chosen style and of its set.
    pub fn names(&self) -> (String, String) {
        (self.chosen.clone().unwrap_or_default(), self.set.clone())
    }

    pub fn rows(&self, styles: &[KeptStyle], paper: &Paper) -> Vec<Row> {
        let shown = styles.iter().filter(|style| style.set == self.set);
        let choices: Vec<Choice> = shown
            .map(|style| Choice {
                name: style.name.clone(),
                art: art_of(style.tool, &style.style, paper),
                press: Press::Order(Order::Style(OwnStyle::Use(style.name.clone()))),
                chosen: self.chosen.as_ref() == Some(&style.name),
                darker: false,
            })
            .collect();
        let is_new = choices.is_empty();
        let mut rows = match is_new {
            true => vec![Row::Note(
                "None yet. Choose a mark whose look you like, then press “Add”.",
            )],
            false => vec![Row::Ready(choices)],
        };
        rows.push(Row::Sets);
        // Names only when they are wanted: of a new set, and of the style that was just used or kept.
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

/// "Red arrow", and "Red arrow 2" if there is one already.
fn free_name(styles: &[KeptStyle], tool: Tool, color: Color) -> String {
    let name = match color_name(color) {
        Some(color) => format!("{color} {}", tool.name().to_lowercase()),
        None => format!("My {}", tool.name().to_lowercase()),
    };
    let is_free = |name: &String| {
        let same = |it: &KeptStyle| it.name.to_lowercase() == name.to_lowercase();
        !styles.iter().any(same)
    };
    let others = (2..).map(|number| format!("{name} {number}"));
    let mut names = std::iter::once(name.clone()).chain(others);
    names.find(is_free).unwrap_or(name)
}

impl PhotoWindow {
    /// The look of the mark that is chosen, or of what the tool puts next. Without a name it gets one.
    pub fn keep_style(&mut self, name: &str) -> Done {
        let chosen = self.work.chosen().first();
        let marks = &self.work.sheet().marks;
        let mark = chosen.and_then(|id| marks.iter().find(|mark| mark.id == *id));
        let tool = mark.map_or(self.work.tool(), |mark| mark.kind.tool());
        let name = match name.trim() {
            "" => {
                let color = main_color(self.work.style(), tool);
                free_name(self.work.own_styles(), tool, color)
            }
            name => name.to_string(),
        };
        self.work.keep_styles_in(&self.kept.set);
        let done = self.change_styles(|work| work.carry_out(&Order::KeepStyle(name.clone())));
        self.show_style(&name, &done);
        done
    }

    pub fn work_with_styles(&mut self, what: &OwnStyle) -> Done {
        let order = Order::Style(what.clone());
        // What the person calls it may not be its whole name.
        let meant = |this: &PhotoWindow, name: &str| {
            let style = this.work.own_style(name);
            style.map_or_else(|| name.to_string(), |style| style.name.clone())
        };
        let name = match what {
            OwnStyle::Use(name) => meant(self, name),
            OwnStyle::Rename(_, new) => new.clone(),
            OwnStyle::Forget(_) => String::new(),
        };
        let done = self.change_styles(|work| work.carry_out(&order));
        self.show_style(&name, &done);
        done
    }

    /// The one that was just used, kept or renamed, with its set. None after one was forgotten.
    fn show_style(&mut self, name: &str, done: &Done) {
        if !matches!(done, Done::Changed(_)) {
            return;
        }
        let style = self.work.own_style(name).filter(|_| !name.is_empty());
        self.kept.chosen = style.map(|style| style.name.clone());
        if let Some(style) = style {
            self.kept.set = style.set.clone();
        }
    }

    pub fn rename_set(&mut self, to: &str) -> Done {
        let old = self.kept.set.clone();
        if to.is_empty() || *to == old {
            return Done::Not(String::new());
        }
        self.work.keep_styles_in(&old);
        let done = self.change_styles(|work| work.rename_set(&old, to));
        if matches!(done, Done::Changed(_)) {
            // As the editor wrote it, without spaces at its ends.
            self.kept.set = to.split_whitespace().collect::<Vec<_>>().join(" ");
        }
        done
    }

    /// Only what the app could keep counts, or it would be gone at the next start.
    fn change_styles(&mut self, change: impl FnOnce(&mut dyn super::Work) -> Done) -> Done {
        let before = self.work.own_styles().to_vec();
        let done = change(&mut *self.work);
        let now = self.work.own_styles();
        if *now != *before
            && let Err(why) = self.host.keep_styles(now)
        {
            self.work.know_own_styles(before);
            return Done::Not(why);
        }
        done
    }

    /// The last one in the menu begins a new set.
    pub fn show_set(&mut self, place: usize, cx: &mut Context<Self>) {
        let sets = self.kept.sets(self.work.own_styles());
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
    use openctrl_picture::Style;

    fn styles(names: &[(&str, &str)]) -> Vec<KeptStyle> {
        let style = |(name, set): &(&str, &str)| KeptStyle {
            name: (*name).into(),
            set: (*set).into(),
            tool: Tool::Arrow,
            style: Style::of(Tool::Arrow),
        };
        names.iter().map(style).collect()
    }

    #[test]
    fn a_style_without_a_name_gets_one_that_is_free() {
        assert_eq!(free_name(&[], Tool::Arrow, Color::RED), "Red arrow");
        let some = styles(&[("red ARROW", "a"), ("Red arrow 2", "b")]);
        assert_eq!(free_name(&some, Tool::Arrow, Color::RED), "Red arrow 3");
        assert_eq!(free_name(&some, Tool::Text, Color(1, 2, 3)), "My text");
    }

    /// The window is there before the styles are read.
    #[test]
    fn styles_that_come_later_are_shown() {
        let styles = styles(&[("One", "Work colors")]);
        let mut kept = Kept::new(&[]);
        kept.follow(&[]);
        assert_eq!(kept.names().1, FIRST_SET);
        kept.follow(&styles);
        assert_eq!(kept.names().1, "Work colors");
        kept.set = "My styles 2".into(); // the person has begun it
        kept.follow(&styles);
        assert_eq!(kept.names().1, "My styles 2");
    }

    #[test]
    fn each_set_shows_its_own_styles() {
        let styles = styles(&[("One", "Work colors"), ("Two", "Home"), ("Three", "Home")]);
        let mut kept = Kept::new(&styles);
        assert_eq!(kept.sets(&styles), ["Work colors", "Home"]);
        let paper = Paper::new(false);
        let shown = |kept: &Kept| match &kept.rows(&styles, &paper)[0] {
            Row::Ready(all) => all.iter().map(|it| it.name.clone()).collect(),
            _ => Vec::new(),
        };
        assert_eq!(shown(&kept), ["One"]);
        kept.set = "Home".into();
        assert_eq!(shown(&kept), ["Two", "Three"]);
        kept.follow(&styles);
        assert_eq!(
            shown(&kept),
            ["Two", "Three"],
            "nobody has asked for another one"
        );
        kept.set = "Empty".into();
        assert!(shown(&kept).is_empty());
        assert_eq!(kept.sets(&styles)[2], "Empty");
    }
}
