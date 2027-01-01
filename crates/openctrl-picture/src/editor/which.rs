//! Which marks are meant by "it", "number 3" or "the second arrow".

use super::words::{Fits, nearly, plain, without_small};
use super::{Asked, Editor, Stop};
use crate::mark::{Mark, MarkId};
use openctrl_core::editor::{Color, Nth, Tool, Which};
use std::sync::Arc;

impl Editor {
    pub(super) fn mark(&self, id: MarkId) -> Option<&Arc<Mark>> {
        self.now.sheet.marks.iter().find(|mark| mark.id == id)
    }

    /// In the order of the list. At least one, or the reason why not.
    pub(super) fn which(&self, which: &Which) -> Result<Vec<MarkId>, Stop> {
        let marks = &self.now.sheet.marks;
        if marks.is_empty() {
            let words = "There is no mark on this picture yet.";
            return Err(Stop::Not(words.into()));
        }
        let all = |fits: &dyn Fn(&Mark) -> bool| -> Vec<MarkId> {
            let fitting = marks.iter().filter(|mark| fits(mark));
            fitting.map(|mark| mark.id).collect()
        };
        let none = |words: String| Err(Stop::Not(words));
        match which {
            Which::Chosen => {
                let it = if self.now.chosen.is_empty() {
                    &self.now.last
                } else {
                    &self.now.chosen
                };
                let it = all(&|mark| it.contains(&mark.id));
                if it.is_empty() {
                    return none("Say which one, for example: number 2.".into());
                }
                Ok(it)
            }
            Which::Numbers(numbers) => {
                let missing = numbers
                    .iter()
                    .find(|number| !(1..=marks.len()).contains(number));
                match missing {
                    Some(number) => none(format!(
                        "There is no number {number} here. The last one is {}.",
                        marks.len()
                    )),
                    None if numbers.is_empty() => none("I did not hear a number.".into()),
                    None => {
                        let fits = |(at, _): &(usize, _)| numbers.contains(&(at + 1));
                        let some = marks.iter().enumerate().filter(fits);
                        Ok(some.map(|(_, mark)| mark.id).collect())
                    }
                }
            }
            Which::Tool(tool, nth) => {
                let fitting = all(&|mark| mark.kind.tool() == *tool);
                self.nth(which, *tool, *nth, fitting)
            }
            Which::Saying(words) => {
                let found = self.saying(words);
                match found.len() {
                    0 => none(format!("No mark says {}.", super::words::short(words))),
                    1 => Ok(found),
                    _ => self.only_mark(which, found),
                }
            }
            Which::All => Ok(all(&|_| true)),
            Which::AllOf(tool) => {
                let fitting = all(&|mark| mark.kind.tool() == *tool);
                if fitting.is_empty() {
                    return none(no_tool(*tool));
                }
                Ok(fitting)
            }
            Which::AllOfColor(color) => {
                let fitting = all(&|mark| is_alike(mark.style.color, *color));
                if fitting.is_empty() {
                    return none("No mark has this color.".into());
                }
                Ok(fitting)
            }
        }
    }

    fn nth(
        &self,
        which: &Which,
        tool: Tool,
        nth: Nth,
        fitting: Vec<MarkId>,
    ) -> Result<Vec<MarkId>, Stop> {
        let count = fitting.len();
        let one = match nth {
            _ if count == 0 => return Err(Stop::Not(no_tool(tool))),
            Nth::Only if count > 1 => return self.only_mark(which, fitting),
            Nth::Only => fitting.first(),
            Nth::Last => fitting.last(),
            Nth::Number(number) => number.checked_sub(1).and_then(|at| fitting.get(at)),
        };
        one.map(|id| vec![*id]).ok_or_else(|| {
            let name = tool.name();
            Stop::Not(match count {
                1 => format!("There is only one of {name} here."),
                _ => format!("There are only {count} of {name} here."),
            })
        })
    }

    fn only_mark(&self, which: &Which, fitting: Vec<MarkId>) -> Result<Vec<MarkId>, Stop> {
        let asked = Asked::Mark(which.clone());
        let number = self.answer_to(&asked);
        match number.and_then(|number| fitting.get(number.checked_sub(1)?)) {
            Some(id) => Ok(vec![*id]),
            None => Err(Stop::WhichMark(asked, fitting)),
        }
    }

    /// The marks with these words in them, the best fitting ones only.
    pub(super) fn saying(&self, words: &str) -> Vec<MarkId> {
        let said = without_small(&plain(words));
        if said.is_empty() {
            return Vec::new();
        }
        let texts: Vec<_> = self
            .now
            .sheet
            .marks
            .iter()
            .filter(|mark| matches!(mark.kind.tool(), Tool::Text | Tool::Bubble))
            .map(|mark| (mark.id, without_small(&plain(&mark.style.words))))
            .collect();
        let steps: [Fits; 3] = [
            &|text| text == said,
            &|text| text.windows(said.len()).any(|part| part == said),
            &|text| {
                let parts = text.windows(said.len());
                parts.into_iter().any(|part| nearly(&said, part)) || nearly(&said, text)
            },
        ];
        let fitting = steps.iter().map(|fits| {
            let fitting = texts.iter().filter(|(_, text)| fits(text));
            fitting.map(|(id, _)| *id).collect::<Vec<_>>()
        });
        fitting
            .into_iter()
            .find(|ids| !ids.is_empty())
            .unwrap_or_default()
    }

    /// With all that belong to the same groups.
    pub(super) fn with_groups(&self, ids: &[MarkId]) -> Vec<MarkId> {
        let marks = &self.now.sheet.marks;
        let is_meant = |mark: &&Arc<Mark>| ids.contains(&mark.id);
        let groups: Vec<u32> = marks
            .iter()
            .filter(is_meant)
            .filter_map(|it| it.group)
            .collect();
        let belongs = |mark: &&Arc<Mark>| {
            is_meant(mark) || mark.group.is_some_and(|group| groups.contains(&group))
        };
        marks.iter().filter(belongs).map(|mark| mark.id).collect()
    }
}

fn no_tool(tool: Tool) -> String {
    format!("There is no mark made with {} here.", tool.name())
}

/// The same color for a person, also if it was made a little lighter.
fn is_alike(one: Color, other: Color) -> bool {
    const MOST: i32 = 70 * 70;
    let apart = |one: u8, other: u8| (i32::from(one) - i32::from(other)).pow(2);
    apart(one.0, other.0) + apart(one.1, other.1) + apart(one.2, other.2) <= MOST
}
