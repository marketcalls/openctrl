//! What a task remembers of a step that goes out to the desktop: what the person agreed to with it, and what it may have done.

use super::*;

/// What is known just before it. The desktop keeps the rest for itself.
pub(super) struct Begun {
    pub doing: String,
    pub risky: Option<Risky>,
    pub deed: Option<(Deed, SystemTime)>,
    pub painted: Option<Painted>,
    pub to: Target,
}

impl Run<'_, '_> {
    /// Also of one that may have run only in part, because nobody does it a second time.
    pub(super) fn remember_what_ran(
        &mut self,
        action: &Action,
        begun: Begun,
        result: &Result<Option<String>, Trouble>,
    ) {
        let Begun {
            doing,
            risky,
            deed,
            painted,
            to,
        } = begun;
        let is_message = risky.is_some_and(|it| it.is_message);
        if let (Some(painted), Ok(_)) = (painted, result) {
            let all = &mut self.memory.painted;
            all.retain(|it| it.place != painted.place);
            all.push(painted);
        }
        let may_have_run = matches!(
            result,
            Ok(_) | Err(Trouble::Paused | Trouble::Unclear | Trouble::NoAnswer)
        );
        if risky.is_some_and(|it| it.counts) && may_have_run {
            self.memory.for_good.push(ForGood {
                step: doing.clone(),
                about: words::about(&to, is_message),
                is_message,
                is_certain: result.is_ok(),
            });
        }
        if risky.is_some_and(|it| it.is_sensitive) && may_have_run {
            self.memory.ran.push(doing);
        }
        if may_have_run {
            self.memory.partner.has_done(action, &to);
            self.memory.drafts.has_done(action, &to);
        }
        if is_message && may_have_run {
            self.memory.partner.has_sent(&to);
            self.memory.drafts.is_there();
            self.memory.told.sent = true;
            self.memory.told.conversation.messages += 1;
        }
        if let Action::Type(_, text) | Action::SetValue(_, text) | Action::Replace { new: text, .. } =
            action
            && may_have_run
        {
            self.memory.told.has_typed(text);
        }
        if let Some((deed, at)) = deed.filter(|_| may_have_run) {
            self.memory.deeds.add(deed, at);
        }
        match selects_much(action) {
            Some(true) if may_have_run => {
                self.memory.told.selected_in = place_of(&to.app, to.window.as_ref());
            }
            Some(false) if result.is_ok() => self.memory.told.selected_in = None,
            _ => {}
        }
    }

    /// What the person agreed to with this step, so that they are not asked about the same once more. `agreed` is nothing if
    /// nobody was asked.
    pub(super) fn remember_the_yes(
        &mut self,
        action: &Action,
        agreed: Option<&(Question, Target)>,
    ) {
        // Whoever is asked about the same site again and again stops reading.
        if let Some((_, target)) = agreed
            && let Some(site) = site(action, target)
            && !self.memory.told.fills_in_secret
        {
            let told = &mut self.memory.told;
            let types = matches!(
                action,
                Action::Type(..) | Action::SetValue(..) | Action::Replace { .. }
            );
            if types && !told.agreed_to_type.contains(&site) {
                told.agreed_to_type.push(site.clone());
            }
            if !told.agreed_sites.contains(&site) {
                told.agreed_sites.push(site);
            }
        }
        let key = agreed.and_then(|(_, target)| key_there(action, target));
        self.memory.told.agreed_keys.extend(key);
        if let Action::OpenUrl(address) = action {
            self.memory.told.opens(address, agreed.is_some());
        }
        // For the question of the app itself that may follow.
        if !matches!(action, Action::WaitFor(..)) {
            let deletes = agreed.and_then(|(question, target)| {
                let place = place_of(&target.app, target.window.as_ref())?;
                Some((place, question.deletes.clone()?))
            });
            self.memory.told.agreed_to_delete = deletes;
        }
    }
}
