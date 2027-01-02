//! What a field holds after a step: whether it took the text as it was written, and whether a form is still there.

use super::*;

impl Run<'_, '_> {
    /// Many fields rewrite a day or a number only once something else has the focus, or when a button is pressed. Each of them is
    /// told once for each text, because the place in a sheet or the number of a page goes on with the work.
    pub(super) fn others_differ(&mut self, action: &Action, now: &Look) -> Option<String> {
        let look = &self.shown.look;
        let own = controls_of(action).filter_map(|id| control(look, id));
        let own: Vec<_> = own.collect();
        // A name from the list that opened below the field.
        let chose = matches!(action, Action::Press(_))
            && own.iter().any(|it| {
                it.in_list
                    || it.in_menu
                    || matches!(it.role, Role::Row | Role::Cell | Role::MenuItem)
            });
        // A form that was sent may show something new in the same field, such as the next guest.
        let sent = finishes(action, look, false) || goes_on(action, look);
        let has_number = |text: &str| text.contains(char::is_numeric);
        let address = address_of(now);
        let has_sheet = now
            .controls
            .iter()
            .any(|it| matches!(it.role, Role::Cell | Role::Row) && is_in_sheet(&it.name));
        let key = match action {
            Action::Key(_, keys) => keys.key.as_str(),
            _ => "",
        };
        let mut different = Vec::new();
        for it in &mut self.memory.filled {
            let is_own = own.iter().any(|own| own.place == it.place);
            // Of these letters, the return key chooses what the app offers, or it sends them. A day or a time it only takes over.
            let is_a_moment = || {
                let wanted = it.wanted.as_ref();
                // "12/03/2027" is no certain day, and just that is why somebody has to look.
                wanted.is_some_and(|(_, text)| {
                    Moment::read(text).is_some() || parts_of_a_day(text).is_some()
                })
            };
            let is_left = key == "tab" || key == "return" && (it.is_cell || is_a_moment());
            // The field above a sheet shows the next cell then.
            if is_own && (key == "return" && !is_left || is_left && !it.is_cell && has_sheet) {
                it.wanted = None;
            }
            let there = the_same(&it.field, it.place, now);
            let Some(there) = there.filter(|_| it.address == address) else {
                continue;
            };
            let value = there.value.clone().unwrap_or_default();
            if value == it.value {
                continue;
            }
            it.value = value.clone();
            if chose && !it.is_cell || is_own && !is_left {
                it.wanted = None;
            }
            let wanted = it.wanted.as_ref();
            let wanted = wanted.filter(|it| !sent || has_number(&it.1) && has_number(&value));
            let is_there = |text: &str| match it.is_cell {
                true => cell_took(&value, text),
                false => took_all(&value, text, it.is_whole),
            };
            if let Some((word, _)) = wanted.filter(|(_, text)| !is_there(text)) {
                let text = wanted.cloned()?.1;
                different.push((it.is_cell, there.name.clone(), word.clone(), text, value));
                it.wanted = None;
            }
        }
        if different.is_empty() {
            return None;
        }
        self.memory.record.spoil();
        let mut told = String::new();
        let (mut fields, mut cells) = (false, false);
        for (is_cell, name, word, text, value) in different {
            let what = if is_cell { "cell" } else { "field" };
            let name = page::quote(&name, WHY, &mut self.memory.masker);
            if word != text {
                self.memory.masker.came_out_as(&word, &value);
                told += &format!(
                    " But meanwhile the {what} {name} does not hold all of it any more. Tell the person which {what} it is."
                );
                continue;
            }
            let value = page::quote(&value, WHY, &mut self.memory.masker);
            told += &format!(" But the {what} {name} now holds {value}.");
            (fields, cells) = (fields || !is_cell, cells || is_cell);
        }
        for (_, advice) in [(fields, DIFFERS), (cells, CELL_DIFFERS)]
            .iter()
            .filter(|it| it.0)
        {
            told += &format!(" {advice}");
        }
        Some(told)
    }

    pub(in crate::task) fn remember_filled(&mut self, action: &Action, now: &Look) {
        let look = &self.shown.look;
        let (id, word) = match action {
            Action::Type(id, text) | Action::SetValue(id, text) => (*id, Some(text)),
            Action::Replace { control, .. } => (*control, None),
            _ => return,
        };
        let Some(before) = control(look, id) else {
            return;
        };
        let real = filled(action, |text| self.memory.masker.fill_in(text));
        let is_cell = is_a_cell(before);
        let is_one = before.role == Role::TextField
            && (real.as_ref()).is_some_and(|it| boxes::steps(&look.controls, it).is_empty());
        let wanted = match (word, &real) {
            // Nobody knows what comes out of a formula.
            (Some(word), Some(Action::Type(_, text) | Action::SetValue(_, text)))
                if is_cell && !text.starts_with('=') =>
            {
                Some((word.trim_end().to_owned(), text.trim_end().to_owned()))
            }
            (Some(word), Some(Action::Type(_, text) | Action::SetValue(_, text))) if is_one => {
                Some((word.clone(), text.clone()))
            }
            _ => None,
        };
        let field = Key::of(&Action::ReadText(id), look);
        let place = before.place;
        let there = the_same(&field, place, now).and_then(|it| it.value.clone());
        // The list that the AI has can be older than its last step.
        let newest = the_same(&field, place, &self.memory.newest.look).cloned();
        let newest = newest.unwrap_or_else(|| before.clone());
        let memory = &mut self.memory;
        memory.was_there(&newest, field.clone(), real.as_ref(), there.as_deref());
        let is_whole = is_cell || is_empty(before) || matches!(action, Action::SetValue(..));
        let is_this = |it: &Filled| it.field == field && it.place == place;
        self.memory.filled.retain(|it| !is_this(it));
        self.memory.filled.push(Filled {
            address: address_of(now),
            value: there.unwrap_or_default(),
            field,
            place,
            wanted,
            is_whole,
            is_cell,
        });
    }

    /// What the AI hears if a field did not take the text as it is. A phone number that a page cuts is the one of somebody else.
    pub(super) fn differs(&mut self, action: &Action, now: &Look) -> Option<String> {
        let (Action::Type(id, _) | Action::SetValue(id, _)) = action else {
            return None;
        };
        let look = &self.shown.look;
        if let Some(cell) = control(look, *id).filter(|it| is_a_cell(it)) {
            return self.cell_differs(action, &cell.clone(), now);
        }
        let before = control(look, *id).filter(|it| it.role == Role::TextField)?;
        let real = filled(action, |text| self.memory.masker.fill_in(text))?;
        let (Action::Type(_, text) | Action::SetValue(_, text)) = &real else {
            return None;
        };
        let field = Key::of(&Action::ReadText(*id), look);
        let boxes = boxes::steps(&look.controls, &real);
        let value = match boxes.is_empty() {
            true => {
                let there = the_same(&field, before.place, now)?;
                there.value.clone().unwrap_or_default()
            }
            // Each of them holds its own part.
            false => {
                let places = boxes.iter().flat_map(controls_of);
                let places = places.filter_map(|id| Some(control(look, id)?.place));
                let there = places.map(|place| {
                    let mut now = now.controls.iter();
                    now.find(|it| it.role == Role::TextField && it.place == place)
                });
                let values = there.map(|it| Some(it?.value.clone().unwrap_or_default()));
                values.collect::<Option<String>>()?
            }
        };
        let is_whole = is_empty(before) || matches!(real, Action::SetValue(..));
        if took_all(&value, text, is_whole) {
            return None;
        }
        self.memory.record.spoil();
        // Nobody recognizes half a card number, so nothing would hide it.
        if real != *action {
            let shorter = filled(action, |text| self.memory.masker.fill_in_shorter(text));
            let is_new = !self.memory.cut.iter().any(|(cut, _)| *cut == field);
            let may_help = is_new && is_whole && shorter.as_ref() != Some(&real);
            if is_new {
                self.memory.cut.push((field, is_whole));
            }
            if let Action::Type(_, word) | Action::SetValue(_, word) = action {
                self.memory.masker.came_out_as(word, &value);
            }
            return Some(if may_help { WITH_GAPS } else { CUT }.into());
        }
        let value = page::quote(&value, WHY, &mut self.memory.masker);
        Some(format!("done, but the field now holds {value}. {DIFFERS}"))
    }

    /// The value came with its tab or return, so the sheet has read it already.
    fn cell_differs(&mut self, action: &Action, cell: &Control, now: &Look) -> Option<String> {
        let (Action::Type(id, word) | Action::SetValue(id, word)) = action else {
            return None;
        };
        let real = filled(action, |text| self.memory.masker.fill_in(text))?;
        let (Action::Type(_, text) | Action::SetValue(_, text)) = &real else {
            return None;
        };
        let field = Key::of(&Action::ReadText(*id), &self.shown.look);
        let value = the_same(&field, cell.place, now)?.value.clone()?;
        let is_left = text.ends_with(['\t', '\n', '\r']) && !text.starts_with('=');
        if !is_left || cell_took(&value, text.trim_end()) {
            return None;
        }
        self.memory.record.spoil();
        let name = page::quote(&cell.name, WHY, &mut self.memory.masker);
        if text != word {
            self.memory.masker.came_out_as(word, &value);
            return Some(format!(
                "done, but the cell {name} does not hold all of it. Tell the person which cell it is."
            ));
        }
        let value = page::quote(&value, WHY, &mut self.memory.masker);
        Some(format!(
            "done, but the cell {name} now holds {value}. {CELL_DIFFERS}"
        ))
    }

    /// A form that was sent is empty or gone. One that was refused still holds what this task wrote into it.
    pub(super) fn form_stays(&self, action: &Action, now: &Look) -> bool {
        let before = &self.memory.newest.look;
        let is_there = |id| {
            let key = Key::of(&Action::ReadText(id), &self.shown.look);
            found_again(&key, now).is_some_and(|control| control.enabled)
        };
        controls_of(action).all(is_there)
            && self.memory.filled.iter().any(|it| {
                let value = |look| found_again(&it.field, look)?.value.as_deref();
                value(now).is_some_and(|now| Some(now) == value(before))
            })
    }
}

/// The AI gets a text in one line, and a clumsy one writes it back like that.
pub(super) fn loses_lines(action: &Action, look: &Look) -> bool {
    let breaks = |text: &str| text.trim().matches('\n').count();
    let value = |id| control(look, id)?.value.as_deref();
    let (old, new) = match action {
        Action::SetValue(id, new) => match value(*id) {
            Some(old) if is_correction(old, new) => (old, new),
            _ => return false,
        },
        Action::Replace { control, old, new } if !new.trim().is_empty() => {
            let value = value(*control).unwrap_or_default();
            match passage::only_place(value, old) {
                Ok(place) => (&value[place], new),
                Err(_) => return false,
            }
        }
        _ => return false,
    };
    breaks(new) * 2 < breaks(old)
}

/// The field with this name, and the one at this place if there are several.
pub(in crate::task) fn the_same<'l>(
    field: &Key,
    place: Place,
    now: &'l Look,
) -> Option<&'l Control> {
    let is_it = |it: &&Control| Key::of(&Action::ReadText(it.id), now) == *field;
    let same: Vec<_> = now.controls.iter().filter(is_it).collect();
    match same[..] {
        [only] => Some(only),
        _ => same.into_iter().find(|it| it.place == place),
    }
}

fn is_empty(field: &Control) -> bool {
    let value = field.value.as_deref();
    value.is_none_or(|it| it.trim().is_empty())
}

pub(super) fn address_of(look: &Look) -> Option<String> {
    let address = look.window.as_ref()?.address.as_ref()?;
    address.as_ref().ok().cloned()
}
