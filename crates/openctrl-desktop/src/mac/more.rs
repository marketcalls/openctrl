//! Adds one thing to what is selected in a list, such as a second file.

use super::act::{Done, SIGN, after_sending, wait_until};
use super::ax::Value;
use super::find::{Found, switched_off};
use super::input;
use super::pointer::{send_mouse, spot_on};
use super::selected::{in_list, selected_in};
use crate::seen::more::{not_in_a_list, not_kept};
use openctrl_core::screen::Signal;

pub fn add(found: &Found, signal: &Signal) -> Done {
    let (element, control) = (found.element()?, found.control()?);
    if !control.enabled {
        return Err(switched_off());
    }
    let place = in_list(element)?.filter(|_| control.role.can_be_selected());
    let (list, item) = place.ok_or_else(not_in_a_list)?;
    let mut wanted = selected_in(&list)?;
    // A second click with Command would take it out again.
    if wanted.contains(&item) {
        return Ok(None);
    }
    wanted.push(item.clone());
    const ROWS: &str = "AXSelectedRows";
    let is_row = item.text("AXRole").as_deref() == Some("AXRow");
    if is_row && list.can_set(ROWS) {
        found.ready(signal)?;
        after_sending(list.set(ROWS, &Value::Many(wanted.clone())), &found.owner())?;
    } else {
        let (x, y) = spot_on(found, &item, control)?;
        send_mouse(found, &[input::click_that_adds(x, y)], x, y, signal)?;
    }
    let has_all = || {
        let now = selected_in(&list).unwrap_or_default();
        wanted.iter().all(|it| now.contains(it))
    };
    match wait_until(SIGN, has_all) {
        true => Ok(None),
        false => Err(not_kept()),
    }
}
