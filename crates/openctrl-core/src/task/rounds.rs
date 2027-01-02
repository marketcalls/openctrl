//! An AI that goes round in circles does not notice it by itself: it opens the same page, closes it, and opens it again.

use super::alive::{Alive, When};
use super::memory::Key;
use super::page::Seen;
use crate::screen::Place;

/// The third time is no accident any more.
const A_CIRCLE: u32 = 3;
/// A step that so many replies have done before may be part of a circle.
const OFTEN: u32 = 2;
/// A longer way back than this is no circle that anybody would notice.
const KEPT: usize = 40;
/// What the AI hears if nothing new has come for some time.
pub(super) const ANOTHER_WAY: &str = "Your last replies brought nothing new, and if that goes on, the task ends. Do not try the same once \
    more. Take a way that you have not tried yet, such as another control, the menu, a shortcut, the address of the page or another \
    app. What openctrl refused stays left out. If there is no other way, do the rest and end, and tell the person what you tried and \
    what is missing.";

/// Where the steps of a task have led.
#[derive(Default)]
pub(super) struct Rounds {
    known: Vec<Round>,
    /// A step has led to where it led before, and nobody has counted that as a trouble yet.
    pub(super) in_a_circle: bool,
    /// The last reply that came to something new.
    news_in: u32,
    /// Since the last step that was never done before.
    alive: Alive,
    /// The last reply before which openctrl looked what lives by itself.
    looked_in: u32,
}

struct Round {
    step: Key,
    /// Without its picture, which would take a lot of memory.
    screen: Seen,
    replies: u32,
    /// The last reply that did it.
    reply: u32,
}

impl Rounds {
    pub(super) fn brings_news(&mut self, reply: u32) {
        self.news_in = reply;
    }

    /// A request that got no reply.
    pub(super) fn does_not_count(&mut self) {
        self.news_in += 1;
    }

    /// How many replies in a row, until this one, only led to what was there before.
    pub(super) fn without_news(&self, reply: u32) -> u32 {
        reply.saturating_sub(self.news_in)
    }

    pub(super) fn knows(&self, screen: &Seen) -> bool {
        self.known
            .iter()
            .any(|it| self.same(&it.screen, screen, &[]))
    }

    /// [`Seen::same`], without the numbers that count by themselves.
    pub(super) fn same(&self, one: &Seen, other: &Seen, painted: &[Place]) -> bool {
        let (one, other) = (self.alive.without(one), self.alive.without(other));
        one.same(&other, painted)
    }

    /// Whether to look once more before this step, because only the AI was thinking since the last look: what has changed meanwhile did
    /// so by itself. That takes time, so only for a step that comes again and again, and once for each reply.
    pub(super) fn wants_a_look(&mut self, step: &Key, reply: u32) -> bool {
        let same = self.known.iter().filter(|it| it.step == *step);
        let is_due = self.looked_in != reply && same.map(|it| it.replies).sum::<u32>() >= OFTEN;
        if is_due {
            self.looked_in = reply;
        }
        is_due
    }

    pub(super) fn sees(&mut self, screen: &Seen, when: When) {
        self.alive.sees(screen, when);
    }

    /// What the AI has to hear after this step. What a single reply does more than once is meant that way and counts once.
    pub(super) fn came_to(&mut self, step: Key, screen: &Seen, reply: u32) -> Option<String> {
        if !self.known.iter().any(|it| it.step == step) {
            self.alive = Alive::default();
        }
        self.alive.sees(screen, When::AfterAStep);
        let is_it = |it: &Round| it.step == step && self.same(&it.screen, screen, &[]);
        let known = self.known.iter().position(is_it);
        let Some(round) = known.map(|at| &mut self.known[at]) else {
            let mut screen = screen.clone();
            screen.look.picture = None;
            if self.known.len() == KEPT {
                self.known.remove(0);
            }
            self.known.push(Round {
                step,
                screen,
                replies: 1,
                reply,
            });
            self.news_in = reply;
            return None;
        };
        if round.reply == reply {
            return None;
        }
        round.reply = reply;
        round.replies += 1;
        let times = round.replies;
        (times >= A_CIRCLE).then(|| {
            self.in_a_circle = true;
            format!(
                "The last step has now led to this same screen {times} times. Unless the person wants just that, do not do it again. \
                 Take another way, or end with done and tell them what you found and what is missing."
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::*;
    use super::super::stage::{Stage, stage};
    use super::ANOTHER_WAY;
    use crate::ai::Thought;
    use crate::screen::Trouble;
    use crate::task::Outcome;

    const ROUND: &str = "has now led to this same screen";

    /// The page "Sound" opens in front of the list and closes again.
    fn settings() -> Vec<Pane> {
        let sound = pane(3, "Settings", "Sound", vec![button("Back", Effect::Close)]);
        let list = vec![
            button("Sound", Effect::Open(Box::new(sound))),
            button("Light", Effect::Switch),
            button("More", Effect::Add("One more line")),
        ];
        vec![pane(2, "Settings", "List", list)]
    }

    #[test]
    fn the_ai_hears_that_it_goes_round_in_circles() {
        let replies = ["Sound", "Back", "Sound", "Back", "Sound"].map(|name| says([press(name)]));
        let mut stage = stage(settings(), replies);
        stage
            .ai
            .replies
            .borrow_mut()
            .push_back(says([done("I cannot find it.")]));
        stage.play("turn the notifications off");
        for request in 1..5 {
            assert!(!stage.told_ai(request).contains(ROUND), "{request}");
        }
        let told = stage.told_ai(5);
        assert!(told.contains(&format!("{ROUND} 3 times")), "{told}");
    }

    /// Whoever gets nowhere needs a better idea.
    #[test]
    fn it_thinks_longer_then() {
        let round = ["Sound", "Back"].into_iter().cycle().take(7);
        let round = round.map(|name| says([press(name)]));
        let mut stage = stage(settings(), []);
        stage.ai.replies.borrow_mut().extend(round);
        stage
            .ai
            .replies
            .borrow_mut()
            .push_back(says([done("I cannot find it.")]));
        stage.play("turn the notifications off");
        let thoughts = stage.ai.thoughts.borrow();
        assert_eq!(thoughts[5..7], [Thought::More, Thought::Much]);
    }

    /// It may need another way first, and that one may be the right one.
    #[test]
    fn a_circle_ends_only_after_the_ai_was_told_to_take_another_way() {
        let round = || {
            let round = ["Sound", "Back"].into_iter().cycle();
            round.map(|name| says([press(name)]))
        };
        let told = "Take a way that you have not tried yet";
        let mut stage = stage(settings(), []);
        stage.ai.replies.borrow_mut().extend(round().take(40));
        let report = stage.play("turn the notifications off");
        let why = Trouble::Failed("I kept coming back to the same place.".into());
        assert_eq!(report.outcome, Outcome::Stuck(why));
        assert_eq!(report.turns, 14, "two new ones, and twelve without any");
        assert_eq!(report.so_far.tried, ["Pressing Sound", "Pressing Back"]);
        let heard: Vec<_> = (0..14)
            .filter(|request| stage.told_ai(*request).contains(told))
            .collect();
        assert_eq!(heard, [8]);

        let mut stage = super::super::stage::stage(settings(), []);
        let other = ["More"].map(|name| says([press(name)]));
        let end = says([press("Light"), done("They are off.")]);
        let replies = round().take(10).chain(other).chain(round().take(10));
        stage.ai.replies.borrow_mut().extend(replies.chain([end]));
        let report = stage.play("turn the notifications off");
        assert_eq!(report.outcome, Outcome::Done("They are off.".into()));
    }

    /// The moments at which a number on the page goes up, if that many things were pressed so far.
    type Counts = fn(Moment, u32, usize) -> Option<u32>;

    /// A page with a number that `counts` in its own way, and buttons that change nothing else.
    fn counting(counts: Counts, steps: &[&'static str], replies: usize) -> Stage {
        let things = vec![
            text("3 people look at this"),
            button("More", Effect::Nothing),
            button("Less", Effect::Nothing),
        ];
        let mut stage = stage(vec![pane(2, "Shop", "Lamps", things)], []);
        let steps = steps.iter().cycle().take(replies);
        let ends = says([done("There is no blue one.")]);
        let replies = steps.map(|name| says([press(name)])).chain([ends]);
        stage.ai.replies.borrow_mut().extend(replies);
        let (mut now, mut moments) = (1000, 0);
        stage.world.borrow_mut().chaos = Some(Box::new(move |moment, world| {
            moments += u32::from(moment == Moment::Think);
            let Some(next) = counts(moment, moments, world.inputs.len()) else {
                return;
            };
            now = if next == 0 { now + 1 } else { next };
            let things = &mut world.front_mut().things;
            things[0].control.name = format!("{now} people look at this");
        }));
        stage
    }

    /// Visitors, prices, how many pieces are left: the page goes on, and the task does not.
    #[test]
    fn a_number_that_counts_by_itself_keeps_no_circle_alive() {
        let whenever_somebody_looks: Counts = |moment, _, _| (moment == Moment::Look).then_some(0);
        // The fake AI thinks twice for each reply with one step.
        let while_it_thinks: Counts = |moment, _, _| (moment == Moment::Think).then_some(0);
        let now_and_then: Counts =
            |moment, at, _| (moment == Moment::Think && at % 7 == 0).then_some(0);
        for (way, counts) in [whenever_somebody_looks, while_it_thinks, now_and_then]
            .into_iter()
            .enumerate()
        {
            for steps in [&["More", "Less"][..], &["More"]] {
                let mut stage = counting(counts, steps, 100);
                let report = stage.play("find the blue one");
                let Outcome::Stuck(Trouble::Failed(why)) = &report.outcome else {
                    panic!("{way}, {steps:?}: {:?}", report.outcome)
                };
                let is_told = why.contains("same place") || why.contains("Nothing changed");
                assert!(is_told, "{way}, {steps:?}: {why}");
                assert!(report.turns < 40, "{way}, {steps:?}: {}", report.turns);
                let heard = (0..report.turns as usize)
                    .filter(|request| stage.told_ai(*request).contains(ANOTHER_WAY))
                    .count();
                assert!(heard > 0, "{way}, {steps:?}: it was never told");
            }
        }
    }

    /// Somebody wants forty of them, and the shop answers at once, or only while the AI thinks about the next press.
    #[test]
    fn a_number_that_goes_up_with_each_step_is_no_circle() {
        let at_once: Counts =
            |moment, _, pressed| (moment == Moment::Settle).then_some(1 + pressed as u32);
        let late: Counts =
            |moment, _, pressed| (moment == Moment::Think).then_some(1 + pressed as u32);
        for counts in [at_once, late] {
            let mut stage = counting(counts, &["More"], 39);
            let report = stage.play("put forty into the cart");
            let end = Outcome::Done("There is no blue one.".into());
            assert_eq!(report.outcome, end);
            for request in 0..report.turns as usize {
                assert!(!stage.told_ai(request).contains(ANOTHER_WAY), "{request}");
            }
        }
    }

    /// Somebody wants the light to blink.
    #[test]
    fn what_one_reply_does_often_is_meant() {
        let blinks = says(["Light"; 6].map(press));
        let mut stage = stage(settings(), [blinks, says([done("It blinked.")])]);
        stage.play("let the light blink three times");
        assert!(!stage.told_ai(1).contains(ROUND));
    }

    #[test]
    fn a_step_that_brings_something_new_each_time_is_no_circle() {
        let more = || says([press("More")]);
        let mut stage = stage(
            settings(),
            [more(), more(), more(), more(), says([done("Done.")])],
        );
        stage.play("show me all of it");
        for request in 1..=4 {
            assert!(!stage.told_ai(request).contains(ROUND), "{request}");
        }
    }
}
