//! Thousands of cuts in any order, next to a model that is slow and so simple that nobody can doubt it: a list with one entry for
//! every thousandth of a second. The numbers are the same in every run.

use super::{Cutter, Done};
use openctrl_core::film::{Back, Changes, Millis, Moment, Order, Part, Recorded, Stretch, Tracks};
use std::sync::Arc;

/// Short, so that many cuts touch and lie over each other.
const LENGTH: u64 = 400;

pub(super) struct Dice(pub u64);

impl Dice {
    pub(super) fn next(&mut self, count: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % count
    }

    fn part(&mut self) -> Part {
        let from = self.next(LENGTH);
        // Often only one or two thousandths, and sometimes up to the end.
        let length = [1, 2, 20, 90, LENGTH][self.next(5) as usize];
        let to = from + 1 + self.next(length);
        Part::between(Millis(from), Millis(to.min(LENGTH)))
    }
}

/// What is left out of the recording, and why.
#[derive(Clone, PartialEq)]
struct Model {
    cut: Vec<bool>,
    own_commands: Vec<bool>,
    start: u64,
    end: u64,
    gone: Vec<Gone>,
}

#[derive(Clone, PartialEq)]
enum Gone {
    Cut(Vec<bool>),
    Off(u64, u64),
}

impl Model {
    fn is_left(&self, at: u64) -> bool {
        let place = at as usize;
        at >= self.start && at < self.end && !self.cut[place] && !self.own_commands[place]
    }

    /// Every thousandth that one sees, in the order of the finished video.
    fn left(&self) -> Vec<u64> {
        (0..LENGTH).filter(|it| self.is_left(*it)).collect()
    }

    fn set(of: &mut [bool], part: Part, value: bool) {
        of[part.from.0 as usize..part.to.0 as usize].fill(value);
    }

    /// Where such a moment is in the recording.
    fn place(&self, moment: Moment, here: u64) -> u64 {
        let left = self.left();
        // After the last thing that is left comes its end.
        let seen = |finished: u64| {
            let last = left.last().map_or(0, |it| it + 1);
            left.get(finished as usize).copied().unwrap_or(last)
        };
        let count = left.len() as u64;
        match moment {
            Moment::Here => here,
            Moment::At(time) => time.0,
            Moment::AfterStart(time) => seen(time.0),
            Moment::BeforeEnd(time) => seen(count.saturating_sub(time.0)),
            Moment::By(further) => {
                let before = left.iter().filter(|it| **it < here).count() as i64;
                seen((before + further).clamp(0, count as i64) as u64)
            }
            Moment::Mark(_) | Moment::NextMark | Moment::MarkBefore => {
                unreachable!("nobody asks for one here")
            }
        }
    }

    /// The same with this order. Nothing if it cannot be carried out.
    fn with(&self, order: &Order, here: u64, first: &Model) -> Option<Model> {
        let mut next = self.clone();
        match order {
            Order::CutOut(Stretch::Between(Moment::At(from), Moment::At(to))) => {
                let before = next.cut.clone();
                Model::set(&mut next.cut, Part::between(*from, *to), true);
                let new = next.cut.iter().zip(&before).map(|(now, then)| now != then);
                next.gone.push(Gone::Cut(new.collect()));
            }
            Order::TrimStart(moment) => {
                next.gone.push(Gone::Off(self.start, self.end));
                next.start = self.place(*moment, here);
            }
            Order::TrimEnd(moment) => {
                next.gone.push(Gone::Off(self.start, self.end));
                next.end = self.place(*moment, here);
            }
            Order::KeepOnly(Stretch::Between(Moment::At(from), Moment::At(to))) => {
                next.gone.push(Gone::Off(self.start, self.end));
                (next.start, next.end) = (from.0, to.0);
            }
            Order::CutOwnCommands => next.own_commands.clone_from(&first.own_commands),
            Order::BringBack(Back::OwnCommands) => next.own_commands.fill(false),
            Order::BringBack(Back::Start) => next.start = 0,
            Order::BringBack(Back::End) => next.end = LENGTH,
            Order::BringBack(Back::Part(Stretch::Between(Moment::At(from), Moment::At(to)))) => {
                Model::set(&mut next.cut, Part::between(*from, *to), false);
                Model::set(&mut next.own_commands, Part::between(*from, *to), false);
            }
            Order::BringBack(Back::Everything) => {
                next = Model {
                    cut: vec![false; LENGTH as usize],
                    own_commands: vec![false; LENGTH as usize],
                    start: 0,
                    end: LENGTH,
                    gone: Vec::new(),
                };
            }
            Order::BringBack(Back::Last) => match next.gone.pop() {
                Some(Gone::Cut(new)) => {
                    let all = next.cut.iter_mut().zip(new);
                    all.filter(|(_, new)| *new)
                        .for_each(|(cut, _)| *cut = false);
                }
                Some(Gone::Off(start, end)) => (next.start, next.end) = (start, end),
                // Then it is the only cut, if there is only one.
                None => {
                    let edges = next.cut.iter().zip(next.cut.iter().skip(1));
                    let begins = edges.filter(|(one, other)| !**one && **other).count();
                    if begins + usize::from(next.cut[0]) != 1 {
                        return None;
                    }
                    next.cut.fill(false);
                }
            },
            Order::Original => return Some(first.clone()),
            _ => unreachable!("nobody asks for it here"),
        }
        let is_same = next.left_out() == self.left_out();
        (!next.left().is_empty() && !is_same).then_some(next)
    }

    fn left_out(&self) -> (&[bool], &[bool], u64, u64) {
        (&self.cut, &self.own_commands, self.start, self.end)
    }
}

fn moment(dice: &mut Dice) -> Moment {
    match dice.next(6) {
        0 => Moment::Here,
        1 => Moment::AfterStart(Millis(dice.next(50))),
        2 => Moment::BeforeEnd(Millis(dice.next(50))),
        3 => Moment::By(dice.next(200) as i64 - 100),
        _ => Moment::At(Millis(dice.next(LENGTH + 1))),
    }
}

fn order(dice: &mut Dice) -> Order {
    let part = dice.part();
    let between = Stretch::Between(Moment::At(part.from), Moment::At(part.to));
    match dice.next(24) {
        0..9 => Order::CutOut(between),
        9 => Order::TrimStart(moment(dice)),
        10 => Order::TrimEnd(moment(dice)),
        11 => Order::KeepOnly(between),
        12 | 13 => Order::BringBack(Back::Part(between)),
        14..17 => Order::BringBack(Back::Last),
        17 => Order::BringBack([Back::Start, Back::End][dice.next(2) as usize]),
        18 => Order::BringBack(Back::OwnCommands),
        19 => Order::CutOwnCommands,
        20 if dice.next(4) == 0 => Order::BringBack(Back::Everything),
        20 if dice.next(4) == 0 => Order::Original,
        20..22 => Order::Undo(1 + dice.next(3) as usize),
        _ => Order::Redo(1 + dice.next(3) as usize),
    }
}

fn recorded(dice: &mut Dice) -> (Recorded, Model) {
    let own = [Part::between(Millis(100), Millis(130)), dice.part()];
    let mut model = Model {
        cut: vec![false; LENGTH as usize],
        own_commands: vec![false; LENGTH as usize],
        start: 0,
        end: LENGTH,
        gone: Vec::new(),
    };
    for part in own {
        Model::set(&mut model.own_commands, part, true);
    }
    let recorded = Recorded {
        length: Millis(LENGTH),
        own_commands: own.into(),
        tracks: Tracks::default(),
        ..Recorded::default()
    };
    (recorded, model)
}

/// Both times, each way, for every single moment.
fn compare(cutter: &Cutter, model: &Model, what: &str) {
    let left = model.left();
    assert_eq!(cutter.length(), Millis(left.len() as u64), "{what}");
    for (finished, at) in left.iter().enumerate() {
        let finished = Millis(finished as u64);
        assert_eq!(cutter.in_recording(finished), Millis(*at), "{what}");
        assert_eq!(cutter.finished(Millis(*at)), finished, "{what}");
    }
    let mut before = 0;
    for at in 0..LENGTH {
        if !model.is_left(at) {
            let here = cutter.finished(Millis(at));
            assert_eq!(here, Millis(before), "the cut itself, {what}");
        } else {
            before += 1;
        }
    }
    let after = Millis(left.len() as u64);
    let last = Millis(left.last().map_or(0, |it| it + 1));
    assert_eq!(cutter.in_recording(after), last, "{what}");
}

#[test]
fn no_cut_is_anywhere_else_than_in_a_slow_and_simple_model() {
    for seed in 1..=30 {
        let dice = &mut Dice(seed * 0x9E37_79B9);
        let (recorded, first) = recorded(dice);
        if first.left().is_empty() {
            continue;
        }
        let changes = Changes::first(&recorded);
        let mut cutter = Cutter::new(Arc::new(recorded), changes);
        let mut states = vec![first.clone()];
        let mut now: usize = 0;
        for step in 0..120 {
            let order = order(dice);
            let here = dice.next(LENGTH + 1);
            let what = format!("{seed}, {step}: {order:?} at {here}");
            let done = cutter.carry_out(&order, Millis(here));
            let is_changed = matches!(done, Done::Changed(_));
            match order {
                Order::Undo(steps) => {
                    assert_eq!(is_changed, now > 0, "{what}");
                    now = now.saturating_sub(steps);
                }
                Order::Redo(steps) => {
                    assert_eq!(is_changed, now + 1 < states.len(), "{what}");
                    now = (now + steps).min(states.len() - 1);
                }
                _ => {
                    let next = states[now].with(&order, here, &first);
                    // Going back to how it was is done also if it is so already.
                    let is_original = order == Order::Original;
                    assert!(
                        is_changed == next.is_some() || is_original,
                        "{what} {done:?}"
                    );
                    if let Some(next) = next
                        && next.left_out() != states[now].left_out()
                    {
                        states.truncate(now + 1);
                        states.push(next);
                        now += 1;
                    }
                }
            }
            assert_eq!(cutter.can_undo(), now > 0, "{what}");
            assert_eq!(cutter.can_redo(), now + 1 < states.len(), "{what}");
            compare(&cutter, &states[now], &what);
        }
    }
}
