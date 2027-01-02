//! Thousands of cuts in any order, next to a model that is slow and so simple that nobody can doubt it: a list with one entry for
//! every thousandth of a second. The numbers are the same in every run.

use super::{Cutter, Done};
use openctrl_core::film::{
    Back, Changes, CutKind, Millis, Moment, Order, Part, Recorded, Steps, Stretch, Tracks,
};
use std::collections::HashMap;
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
    /// What each cut of the person still takes out, in the order in which they were said.
    cuts: Vec<Vec<bool>>,
    own_commands: Vec<bool>,
    start: u64,
    end: u64,
    gone: Vec<Gone>,
}

#[derive(Clone, PartialEq)]
enum Gone {
    /// By its place in the list.
    Cut(usize),
    Off(u64, u64),
}

impl Model {
    fn is_cut(&self, at: u64) -> bool {
        self.cuts.iter().any(|it| it[at as usize])
    }

    fn is_left(&self, at: u64) -> bool {
        let is_own = self.own_commands[at as usize];
        at >= self.start && at < self.end && !self.is_cut(at) && !is_own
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
                if (from.0..to.0).all(|at| self.is_cut(at)) {
                    return None;
                }
                let mut cut = vec![false; LENGTH as usize];
                Model::set(&mut cut, Part::between(*from, *to), true);
                next.gone.push(Gone::Cut(next.cuts.len()));
                next.cuts.push(cut);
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
                for cut in &mut next.cuts {
                    Model::set(cut, Part::between(*from, *to), false);
                }
                Model::set(&mut next.own_commands, Part::between(*from, *to), false);
            }
            Order::BringBack(Back::Everything) => {
                next = Model::whole();
            }
            Order::BringBack(Back::Last) => loop {
                match next.gone.pop()? {
                    Gone::Cut(cut) if next.cuts[cut].contains(&true) => {
                        next.cuts[cut].fill(false);
                        break;
                    }
                    Gone::Off(start, end) if start < next.start || end > next.end => {
                        next.start = start.min(next.start);
                        next.end = end.max(next.end);
                        break;
                    }
                    _ => {} // it came back in another way
                }
            },
            Order::Original => return Some(first.clone()),
            _ => unreachable!("nobody asks for it here"),
        }
        let is_same = next.left_out() == self.left_out();
        (!next.left().is_empty() && !is_same).then_some(next)
    }

    /// Of a cut, only what it still takes out counts.
    fn left_out(&self) -> (Vec<&Vec<bool>>, &[bool], u64, u64) {
        let cuts = self.cuts.iter().filter(|it| it.contains(&true));
        (cuts.collect(), &self.own_commands, self.start, self.end)
    }

    fn whole() -> Model {
        Model {
            cuts: Vec::new(),
            own_commands: vec![false; LENGTH as usize],
            start: 0,
            end: LENGTH,
            gone: Vec::new(),
        }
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
    let mut model = Model::whole();
    for part in own {
        Model::set(&mut model.own_commands, part, true);
    }
    let recorded = Recorded {
        length: Millis(LENGTH),
        own_commands: own.to_vec().into(),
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

/// Every thousandth of the recording that one sees.
fn seen(cutter: &Cutter) -> Vec<Millis> {
    let finished = (0..cutter.length().0).map(Millis);
    finished.map(|it| cutter.in_recording(it)).collect()
}

/// The list itself: in order, nothing empty in it, and every id stands for one thing only, as long as somebody works.
fn look_at_the_list(cutter: &Cutter, known: &mut HashMap<u64, (Part, CutKind)>, what: &str) {
    let cuts = &cutter.changes().cuts;
    assert!(cuts.is_sorted_by_key(|it| (it.part.from, it.part.to, it.id)));
    for (place, cut) in cuts.iter().enumerate() {
        assert!(!cut.part.is_empty(), "{what}");
        assert_eq!(cutter.changes().number_of(cut.id), Some(place + 1));
        let this = (cut.part, cut.kind.clone());
        let before = known.entry(cut.id).or_insert(this.clone());
        assert_eq!(*before, this, "{} was given twice, {what}", cut.id);
    }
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
        let mut cutter = Cutter::new(Arc::new(recorded), changes, Steps::default());
        let mut states = vec![first.clone()];
        let mut known = HashMap::new();
        let mut now: usize = 0;
        for step in 0..120 {
            let order = order(dice);
            let here = dice.next(LENGTH + 1);
            let what = format!("{seed}, {step}: {order:?} at {here}");
            let before = seen(&cutter);
            let done = cutter.carry_out(&order, Millis(here));
            if let Order::BringBack(_) = order {
                let after = seen(&cutter);
                let is_there = |it: &Millis| after.binary_search(it).is_ok();
                assert!(before.iter().all(is_there), "took something away, {what}");
            }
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
            look_at_the_list(&cutter, &mut known, &what);
        }
    }
}
