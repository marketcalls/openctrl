//! An AI that goes round in circles does not notice it by itself: it opens the same page, closes it, and opens it again.

use super::memory::Key;
use super::page::Seen;

/// The third time is no accident any more.
const A_CIRCLE: u32 = 3;
/// A longer way back than this is no circle that anybody would notice.
const KEPT: usize = 40;

/// Where the steps of a task have led.
#[derive(Default)]
pub(super) struct Rounds {
    known: Vec<Round>,
    /// A step has led to where it led before, and nobody has counted that as a trouble yet.
    pub(super) in_a_circle: bool,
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
    /// What the AI has to hear after this step. What a single reply does more than once is meant that way and counts once.
    pub(super) fn came_to(&mut self, step: Key, screen: &Seen, reply: u32) -> Option<String> {
        let known = self.known.iter_mut();
        let mut same = known.filter(|it| it.step == step && it.screen.same(screen, &[]));
        let Some(round) = same.next() else {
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
    use super::super::stage::stage;
    use crate::ai::Thought;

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
