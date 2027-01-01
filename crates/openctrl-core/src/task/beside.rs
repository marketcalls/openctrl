//! The person works in the same window as openctrl.
//!
//! What the AI planned, it planned for the window that it saw. If the person has clicked or typed there since, they may have pressed
//! the same button themselves, or have opened another chat. So nothing is sent, written or pasted before the AI has looked
//! again. Everything else goes on.

use super::run::Run;
use crate::action::Action;
use crate::safety::pastes;
use crate::screen::Target;

impl Run<'_, '_> {
    /// What the AI hears instead, if it has to look first. `counts` is whether this step would need a yes, or the words of the
    /// person were that yes.
    pub(super) fn was_changed_by_them(
        &mut self,
        action: &Action,
        target: &Target,
        counts: bool,
    ) -> Option<String> {
        let types = matches!(
            action,
            Action::Type(..) | Action::SetValue(..) | Action::Replace { .. }
        );
        let writes = types || pastes(action, target);
        let since = self.shown.began.filter(|_| counts || writes)?;
        let clicked = self.worker.desktop.person_clicked_here();
        let typed = self.worker.desktop.person_did().typed;
        let elsewhere = self.away.until;
        let typed = typed.filter(|at| elsewhere.is_none_or(|until| *at > until));
        let was_here = clicked.max(typed).is_some_and(|at| at >= since);
        let hint = match action {
            Action::Type(..) => CARET,
            _ => "",
        };
        was_here.then(|| format!("{WAS_HERE}{hint}"))
    }
}

/// For the AI.
const WAS_HERE: &str = "not done. The person clicked or typed in this window themselves since you last saw it. What you want to do \
    may be done already, or something else may be open now. Look at what is there, and do only what is left.";
/// A text goes to where the caret is if its field has the keyboard already.
const CARET: &str = " The caret may stand somewhere else now. If you write on behind a text, put the caret at its end first.";

#[cfg(test)]
mod tests {
    use super::super::fake::*;
    use super::super::stage::{Stage, stage};
    use super::*;
    use crate::action::Keys;
    use crate::ai::Step;
    use crate::screen::WindowId;
    use std::time::Instant;

    /// Everywhere before the step that matters is under way.
    const BEFORE: [(Moment, u32); 7] = [
        (Moment::Think, 0),
        (Moment::Think, 1),
        (Moment::Find, 0),
        (Moment::Find, 1),
        (Moment::Judge, 0),
        (Moment::Judge, 1),
        (Moment::Act, 0),
    ];

    fn looks() -> Says {
        says([step(Step::Say("It is done already.".into()))])
    }

    #[track_caller]
    fn heard_of_it(stage: &Stage, what: &str) {
        assert_eq!(stage.requests(), 2, "{what}");
        assert!(stage.told_ai(1).contains(WAS_HERE), "{what}");
    }

    /// Two orders cost twice, also if one of them comes from the person.
    #[test]
    fn what_they_have_pressed_themselves_is_not_pressed_again() {
        for (moment, before) in BEFORE {
            let things = vec![
                button("Light", Effect::Nothing),
                button("Send", Effect::Add("It is on its way")),
            ];
            let buys = says([press("Light"), press("Send"), done("Sent.")]);
            let shop = pane(1, "Shop", "Cart", things);
            let mut stage = stage(vec![shop], [buys, looks(), looks()]);
            stage.after(before, moment, |w| w.person_presses("Send"));
            stage.play("send the order");
            let what = format!("{moment:?} {before}");
            let sent = stage.inputs().iter().any(|it| it.contains("Send"));
            assert!(!sent, "{what}");
            let told = stage.told_ai(1);
            assert!(told.contains("It is on its way"), "{what}");
            // Under way, the step before it can notice by itself that something else is there now.
            assert!(told.contains("not done."), "{what}");
        }
    }

    /// The field has the same name in every chat.
    #[test]
    fn nothing_goes_to_somebody_else_after_they_opened_another_chat() {
        for (moment, before) in BEFORE {
            let sends = says([fill("Message", "hi"), press("Send"), done("Sent.")]);
            let mut stage = stage(vec![chat()], [sends, looks()]);
            stage.after(before, moment, |w| {
                w.person_clicks(WindowId(1));
                w.front_mut().window.title = "Kim".into();
            });
            stage.play("send hi to Sam");
            let what = format!("{moment:?} {before}");
            assert_eq!(stage.sent(), [""; 0], "{what}");
            // At the moment of the input itself nobody can look any more.
            let filled = stage.inputs().iter().any(|it| it.ends_with("in Kim"));
            assert!(!filled || moment == Moment::Act, "{what}");
            heard_of_it(&stage, &what);
        }
    }

    /// A picture on the clipboard is as good as a text. Nobody can take it back from a chat that sends it at once.
    #[test]
    fn nothing_is_pasted_for_somebody_else_after_they_opened_another_chat() {
        for (moment, before) in BEFORE {
            let pastes = on("Message", |id| {
                let keys = Keys {
                    key: "v".into(),
                    main: true,
                    ..Keys::default()
                };
                Action::Key(id, keys)
            });
            let puts = says([press("Emoji"), pastes, done("It is there.")]);
            let mut stage = stage(vec![chat()], [puts, looks()]);
            stage.after(before, moment, |w| {
                w.person_clicks(WindowId(1));
                w.front_mut().window.title = "Kim".into();
            });
            stage.play("put the picture into the chat with Sam");
            let what = format!("{moment:?} {before}");
            let pasted = stage.inputs().iter().any(|it| it.starts_with("v "));
            assert!(!pasted, "{what}");
            heard_of_it(&stage, &what);
        }
    }

    /// They write on in the field of openctrl, because they did not notice it.
    #[test]
    fn what_they_have_written_into_a_message_is_not_sent() {
        let mut stage = stage(vec![chat()], [sends(), looks()]);
        stage.after(1, Moment::Find, |w| w.person_types("Message", " my secret"));
        stage.play("send hi to Sam");
        assert_eq!(stage.sent(), [""; 0]);
        heard_of_it(&stage, "");
    }

    fn sends() -> Says {
        says([fill("Message", "hi"), press("Send"), done("Sent.")])
    }

    /// That is a key as well, and it goes to the bar of openctrl.
    #[test]
    fn a_question_may_be_answered_with_a_key() {
        let mut stage = stage(vec![chat()], [sends()]);
        stage.person.yes = [true].into();
        stage.at(Moment::Question, |w| w.did.typed = Some(Instant::now()));
        stage.play("write something nice to Sam");
        assert_eq!((stage.sent(), stage.requests()), (vec!["hi".into()], 1));
        assert_eq!(stage.person.questions.len(), 1);
    }

    /// What can be done twice needs no second look, and neither does a hand that only moves.
    #[test]
    fn whoever_only_clicks_or_moves_the_mouse_beside_it_costs_no_time() {
        let lamp = || {
            vec![pane(
                1,
                "Lamps",
                "Hall",
                vec![button("Light", Effect::Switch)],
            )]
        };
        let replies = [says([press("Light"), press("Light"), done("Done.")])];
        let mut stage = stage(lamp(), replies);
        stage.at(Moment::Find, |w| w.person_clicks(WindowId(1)));
        stage.play("switch the light twice");
        assert_eq!((stage.inputs().len(), stage.requests()), (2, 1));
        let mut stage = self::stage(vec![chat()], [sends()]);
        stage.at(Moment::Find, |w| w.did.moved = Some(Instant::now()));
        stage.play("send hi to Sam");
        assert_eq!((stage.sent(), stage.requests()), (vec!["hi".into()], 1));
    }
}
