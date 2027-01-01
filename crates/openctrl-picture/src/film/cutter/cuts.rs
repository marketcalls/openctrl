//! Cutting out, cutting off, and bringing back. Each cut stays in the list of the video, so this only finds the right one and says what
//! became of it.

use super::{Cutter, Done, Moments};
use openctrl_core::film::{
    Back, By, Changes, Cut, CutKind, CutState, Millis, Moment, Order, Part, Stretch,
};

/// What was taken away, for "bring it back". The list of the cuts knows only that they were made, and not that something was cut off
/// between them.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Gone {
    /// One cut, by its id. Several if only the middle of it came back.
    Cut(Vec<u64>),
    /// Something was cut off. This is where the video began and ended before.
    Off(Millis, Option<Millis>),
}

/// Whoever cut something out may want that nobody sees it.
const ONLY_YOU: &str = "Only you can bring back what was cut out. Say that yourself.";
const NOTHING_LEFT: &str = "Then nothing would be left of the video.";
const NOTHING_NEW: &str = "That changes nothing. Go to the place first, or say it, such as \u{201c}the first five seconds\u{201d} or \
     \u{201c}from 0:12 to 0:18\u{201d}.";
const NOTHING_GONE: &str = "Nothing that you cut out is left to bring back. Say the place, such as \u{201c}from 0:12 to 0:18\u{201d}.";

/// Of a video that is opened again, in the order in which it was made. Nobody knows when something was cut off, so that comes back after
/// all cuts.
pub(super) fn gone(changes: &Changes) -> Vec<Gone> {
    let is_whole = changes.start == Millis(0) && changes.end.is_none();
    let off = (!is_whole).then_some(Gone::Off(Millis(0), None));
    let cuts = changes.cuts.iter();
    let cuts = cuts.filter(|it| it.is_out() && !it.is_own_command());
    let mut ids: Vec<u64> = cuts.map(|it| it.id).collect();
    ids.sort_unstable();
    let cuts = ids.into_iter().map(|id| Gone::Cut(vec![id]));
    off.into_iter().chain(cuts).collect()
}

impl Cutter {
    pub(super) fn cut(&mut self, order: &Order, here: Millis, by: &By) -> Result<Done, String> {
        let mut next = self.now().clone();
        let words = match order {
            Order::CutOut(stretch) => {
                let part = self.part(*stretch, here)?;
                if next.changes.not_cut_yet(part).is_empty() {
                    return Err(NOTHING_NEW.into());
                }
                let id = next.changes.add_cut(part, by.clone(), CutKind::Said);
                next.gone.push(Gone::Cut(id.into_iter().collect()));
                format!("Cut out from {} to {}.", part.from, part.to)
            }
            Order::CutOwnCommands => {
                next.changes.set_own_commands(CutState::Out);
                "What you said to openctrl is cut out.".into()
            }
            Order::BringBack(back) => self.bring_back(*back, here, &mut next)?,
            _ => self.cut_off(order, here, &mut next)?,
        };
        let left = next.changes.cuts(self.recorded());
        let length = left.length();
        if length.is_zero() {
            return Err(NOTHING_LEFT.into());
        }
        if *by != By::Person && !left.is_within(&self.now().changes.cuts(self.recorded())) {
            return Err(ONLY_YOU.into());
        }
        if next.changes == self.now().changes {
            return Err(NOTHING_NEW.into());
        }
        self.set_now(next);
        let length = Millis::from(length);
        Ok(Done::Changed(format!("{words} It is {length} long now.")))
    }

    fn cut_off(&self, order: &Order, here: Millis, next: &mut Moments) -> Result<String, String> {
        let changes = &mut next.changes;
        next.gone.push(Gone::Off(changes.start, changes.end));
        // The end of the recording stays the end, also if the person names it.
        let end = |it: Millis| (it < self.recorded().length).then_some(it);
        let begins = |it: Millis| format!("The video begins at {it}.");
        let ends = |it: Millis| format!("The video ends at {it}.");
        Ok(match order {
            Order::TrimStart(moment) => {
                changes.start = self.place(*moment, here)?;
                begins(changes.start)
            }
            Order::TrimEnd(moment) => {
                let place = self.place(*moment, here)?;
                changes.end = end(place);
                ends(place)
            }
            Order::KeepOnly(stretch) => {
                let part = self.part(*stretch, here)?;
                (changes.start, changes.end) = (part.from, end(part.to));
                format!("{} {}", begins(part.from), ends(part.to))
            }
            _ => return Err(String::new()), // nobody asks for anything else
        })
    }

    fn bring_back(&self, back: Back, here: Millis, next: &mut Moments) -> Result<String, String> {
        let changes = &mut next.changes;
        match back {
            Back::Last => return last(next),
            Back::Number(number) => {
                let cut = self.numbered(number)?;
                let (id, part) = (cut.id, cut.part);
                if !cut.is_out() {
                    return Err(format!("Number {number} is back already."));
                }
                changes.set_cut(id, CutState::Back);
                let still = still_out(changes, part);
                return Ok(format!("Number {number} is back.{still}"));
            }
            Back::Start => changes.start = Millis(0),
            Back::End => changes.end = None,
            Back::Part(stretch) => {
                let part = self.part(stretch, here)?;
                for (old, new) in changes.bring_back(part) {
                    for gone in &mut next.gone {
                        if let Gone::Cut(ids) = gone
                            && ids.contains(&old)
                        {
                            ids.push(new);
                        }
                    }
                }
                let still = still_out(changes, part);
                return Ok(format!("It is back.{still}"));
            }
            Back::OwnCommands => changes.set_own_commands(CutState::Back),
            Back::Everything => {
                changes.bring_back(Part::between(Millis(0), Millis(u64::MAX)));
                (changes.start, changes.end) = (Millis(0), None);
                next.gone.clear();
            }
        }
        Ok("It is back.".into())
    }

    /// One of the cuts, as the timeline counts them.
    fn numbered(&self, number: usize) -> Result<&Cut, String> {
        let changes = &self.now().changes;
        changes.cut(number).ok_or_else(|| match changes.cuts.len() {
            0 => "Nothing is cut out of this video.".into(),
            1 => "There is only number 1.".into(),
            count => format!("There are only the numbers 1 to {count}."),
        })
    }

    pub(super) fn part(&self, stretch: Stretch, here: Millis) -> Result<Part, String> {
        let part = match stretch {
            Stretch::Chosen => self
                .chosen()
                .ok_or("Say from where to where, such as \u{201c}from 0:12 to 0:18\u{201d}.")?,
            Stretch::Between(from, to) => {
                Part::between(self.place(from, here)?, self.place(to, here)?)
            }
            Stretch::Everything => Part::between(Millis(0), self.recorded().length),
        };
        match part.is_empty() {
            true => Err("This part is empty. Say from where to where.".into()),
            false => Ok(part),
        }
    }

    /// Where a moment is in the recording.
    pub(super) fn place(&self, moment: Moment, here: Millis) -> Result<Millis, String> {
        /// While it plays, a marked place stays "this one" for so many thousandths of a second. The one before it is meant then.
        const JUST_PASSED: u64 = 1_000;
        let recorded = self.recorded();
        let (length, marks) = (recorded.length, &recorded.marks);
        let finished = self.length().0;
        let place = match moment {
            Moment::Here => here,
            Moment::At(time) if time > length => {
                return Err(format!("The recording is only {length} long."));
            }
            Moment::At(time) => time,
            Moment::AfterStart(time) => self.in_recording(time),
            Moment::BeforeEnd(time) => self.in_recording(Millis(finished.saturating_sub(time.0))),
            Moment::By(further) => {
                let place = self.finished(here).0.saturating_add_signed(further);
                self.in_recording(Millis(place.min(finished)))
            }
            Moment::Mark(number) => {
                let mark = number.checked_sub(1).and_then(|it| marks.get(it));
                *mark.ok_or_else(|| match marks.len() {
                    0 => "No place was marked while this was recorded.".into(),
                    count => format!("There are only {count} marked places."),
                })?
            }
            Moment::NextMark => {
                let next = marks.iter().find(|it| **it > here);
                *next.ok_or("No marked place comes after this one.")?
            }
            Moment::MarkBefore => {
                let marks = marks.iter().rev();
                let mut before = marks.skip_while(|it| it.0 + JUST_PASSED > here.0);
                *before
                    .next()
                    .ok_or("No marked place comes before this one.")?
            }
        };
        Ok(place.min(length))
    }
}

/// What was taken away last and is still away.
fn last(next: &mut Moments) -> Result<String, String> {
    let changes = &mut next.changes;
    while let Some(gone) = next.gone.pop() {
        match gone {
            Gone::Off(start, end) => {
                // One of both can have come back already in another way, and then it stays.
                let start = start.min(changes.start);
                let end = end.and_then(|it| Some(it.max(changes.end?)));
                if (start, end) != (changes.start, changes.end) {
                    (changes.start, changes.end) = (start, end);
                    return Ok("It is back.".into());
                }
            }
            Gone::Cut(ids) => {
                let cuts = changes.cuts.iter();
                let cuts = cuts.filter(|it| it.is_out() && ids.contains(&it.id));
                let cuts: Vec<(u64, Part)> = cuts.map(|it| (it.id, it.part)).collect();
                let (Some(first), Some(last)) = (cuts.first(), cuts.last()) else {
                    continue;
                };
                let all = Part::between(first.1.from, last.1.to);
                for (id, _) in &cuts {
                    changes.set_cut(*id, CutState::Back);
                }
                let still = still_out(changes, all);
                return Ok(format!("{} to {} is back.{still}", all.from, all.to));
            }
        }
    }
    Err(NOTHING_GONE.into())
}

/// Why one does not see all of this although it is back.
fn still_out(changes: &Changes, part: Part) -> String {
    if let Some(number) = changes.first_over(part) {
        return format!(" But number {number} still takes out some of it.");
    }
    let is_off = part.from < changes.start || changes.end.is_some_and(|end| part.to > end);
    match is_off {
        true => " But some of it lies outside of where the video begins and ends.".into(),
        false => String::new(),
    }
}
