//! Changes the look of marks that are there already, or of what a tool puts next.

use super::look;
use super::put::{bend, check_words, side_of};
use super::shape::sized;
use super::words::short;
use super::{Editor, Stop};
use crate::mark::{Kind, Mark, MarkId, Style};
use openctrl_core::editor::{Point, Setting, Tool, Which};

impl Editor {
    pub(super) fn set(&mut self, which: &Which, settings: &[Setting]) -> Result<String, Stop> {
        check_words(settings)?;
        let nothing_chosen = *which == Which::Chosen && self.now.chosen.is_empty();
        let sets_tool = self.tool.leaves_a_mark() || look_matters(self.tool);
        if nothing_chosen && (sets_tool || self.now.last.is_empty()) {
            return self.set_tool(settings);
        }
        let ids = self.which(which)?;
        let before = self.now.sheet.marks.clone();
        let mut fits = false;
        for id in &ids {
            fits |= self.set_one(*id, settings);
        }
        self.count_steps(&ids, settings);
        self.now.last.clone_from(&ids);
        if !fits {
            let tool = self
                .mark(ids[0])
                .map_or("This", |mark| mark.kind.tool().name());
            return Err(Stop::Not(format!("{tool} does not have that.")));
        }
        if self.now.sheet.marks == before {
            return Err(Stop::Not(
                "It is like that already, or it goes no further.".into(),
            ));
        }
        Ok(self.said(&ids, "changed"))
    }

    fn set_tool(&mut self, settings: &[Setting]) -> Result<String, Stop> {
        let tool = self.tool;
        let style = &mut self.styles[tool as usize];
        if !look::apply(style, tool, settings) {
            return Err(Stop::Not(format!("{} does not have that.", tool.name())));
        }
        if let (Tool::Steps, Some(Setting::Number(number))) = (tool, number_in(settings)) {
            self.now.next_step = *number;
        }
        Ok(format!("Next {} looks like that", tool.name()))
    }

    /// False if this mark has none of these settings.
    fn set_one(&mut self, id: MarkId, settings: &[Setting]) -> bool {
        let Some(mark) = self.mark(id).cloned() else {
            return false;
        };
        let tool = mark.kind.tool();
        let mut new = Mark::clone(&mark);
        let mut fits = look::apply(&mut new.style, tool, settings);
        for setting in settings {
            // What has no size of its own is as big as its box.
            if let Setting::Size(by) = setting
                && !look::fits(tool, setting)
            {
                new = self.resized(&new, look::factor(*by));
                fits = true;
            }
        }
        if fits {
            let new = self.refitted(new, &mark);
            self.change(id, |_| new);
        }
        fits
    }

    /// Steps that get a number together count on from it, and so does the next one.
    fn count_steps(&mut self, ids: &[MarkId], settings: &[Setting]) {
        let Some(Setting::Number(first)) = number_in(settings) else {
            return;
        };
        let mut number = *first;
        for id in ids {
            let is_step = self
                .mark(*id)
                .is_some_and(|mark| matches!(mark.kind, Kind::Step(_)));
            if is_step {
                self.change(*id, |mark| {
                    let mut new = mark.clone();
                    new.style.number = number;
                    new
                });
                number = number.saturating_add(1);
                self.now.next_step = number;
            }
        }
    }

    /// After its look has changed: as big as it has to be now, and still in the picture.
    fn refitted(&self, mut new: Mark, old: &Mark) -> Mark {
        let room = self.empty_room();
        let (style, was) = (&mut new.style, &old.style);
        match &mut new.kind {
            Kind::Arrow {
                from,
                to,
                bend: pulled,
            }
            | Kind::Line {
                from,
                to,
                bend: pulled,
            } => {
                if style.curved != pulled.is_some() {
                    *pulled = style.curved.then(|| bend(&room, *from, *to));
                }
            }
            Kind::Symbol(area) if style.size != was.size => {
                let side = side_of(style, &room);
                *area = sized(area.center(), (side, side));
            }
            Kind::Text { at, width } => {
                let center = self.ruler().area(old).center();
                let most = (room.picture.width, room.picture.height);
                let (broken, size) = self.fit(style, *width, most);
                // Grows from its left side, as it does while somebody writes.
                let top = center.y - size.1 / 2.0;
                *at = if style.words == was.words {
                    Point { x: at.x, y: top }
                } else {
                    *at
                };
                *width = broken;
            }
            Kind::Bubble { area, .. } => {
                let has_words = |it: &Style| {
                    (
                        (it.words.clone(), it.font.clone(), it.bubble, it.grows),
                        (it.size, it.line_space, it.bold, it.italic),
                    )
                };
                if style.grows && has_words(style) != has_words(was) {
                    *area = sized(area.center(), self.bubble_size(style));
                }
            }
            Kind::Magnify { from, at } if style.bigger != was.bigger => {
                let picture = room.picture;
                let most = (picture.width / from.width).min(picture.height / from.height);
                style.bigger = style.bigger.min(most.max(look::LEAST_BIGGER));
                let size = (from.width * style.bigger, from.height * style.bigger);
                *at = sized(at.center(), size);
            }
            _ => {}
        }
        self.brought_in(new, old)
    }

    pub(super) fn keep_style(&mut self, name: &str) -> Result<String, Stop> {
        let chosen = self.now.chosen.first().or(self.now.last.last());
        let (tool, style) = match chosen.and_then(|id| self.mark(*id)) {
            Some(mark) => (mark.kind.tool(), mark.style.clone()),
            None => (self.tool, self.style_of(self.tool).clone()),
        };
        self.own.keep(name, tool, &style)
    }

    pub(super) fn use_style(&mut self, name: &str) -> Result<String, Stop> {
        let own = self.own.named(name)?.clone();
        let name = short(&own.name);
        if self.now.chosen.is_empty() {
            let tool = if self.tool.leaves_a_mark() {
                self.tool
            } else {
                own.tool
            };
            let style = &mut self.styles[tool as usize];
            own.onto(style, tool);
            self.tool = tool;
            return Ok(format!("{} uses {name}", tool.name()));
        }
        let ids = self.now.chosen.clone();
        for id in &ids {
            let Some(mark) = self.mark(*id).cloned() else {
                continue;
            };
            let mut new = Mark::clone(&mark);
            own.onto(&mut new.style, mark.kind.tool());
            let new = self.refitted(new, &mark);
            self.change(*id, |_| new);
        }
        self.now.last = ids;
        Ok(format!("Uses {name}"))
    }
}

fn number_in(settings: &[Setting]) -> Option<&Setting> {
    let mut all = settings.iter();
    all.find(|setting| matches!(setting, Setting::Number(_)))
}

/// These leave no mark, but what they do next depends on their settings.
fn look_matters(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::Area | Tool::SameColor | Tool::Fill | Tool::Eraser
    )
}
