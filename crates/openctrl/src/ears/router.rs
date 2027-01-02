//! Which key or click the microphone belongs to right now.

use super::{Order, lock};
use crate::voice::player::OwnPlayer;
use openctrl_core::hold::{Cancel, Change, HoldKey};
use openctrl_ui::AtWork;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

/// Passes what happens to a key on to whoever listens at that moment.
#[derive(Clone, Default)]
pub struct Router {
    held: Arc<Mutex<Option<Held>>>,
    /// Counts the times that it listened hands-free.
    number: Arc<AtomicU64>,
    /// What openctrl does that a word could stop. The bar tells with every moment that it shows.
    pub at_work: Arc<Mutex<AtWork>>,
    pub player: OwnPlayer,
}

struct Held {
    number: u64,
    /// Nothing while it listens hands-free.
    key: Option<HoldKey>,
    /// It only waits, such as for the microphone.
    pauses: bool,
    /// The person wants it now, and it did not only begin because the bar opened.
    asked: bool,
    /// Only because somebody said the name. Any hand makes it a usual one.
    called: bool,
    changes: Sender<Change>,
}

pub const CLOSE: Change = Change::Cancel(Cancel::OtherKey);

impl Router {
    /// Gives back what has to begin with it, if anything.
    pub fn pass_on(&self, key: HoldKey, change: Change) -> Option<Order> {
        let mut current = self.current();
        if let Some(held) = &*current
            && held.key == Some(key)
            && change != Change::Begin
        {
            let _ = held.changes.send(change); // it may have ended by itself
            if change != Change::SoonOver {
                *current = None;
            }
            return None;
        }
        let begins = change == Change::Begin;
        if !begins && change != Change::Cancel(Cancel::Password) {
            return None;
        }
        let (send, changes) = channel();
        if begins {
            // There is only one microphone, and whoever holds a key wants it now.
            if let Some(before) = current.replace(Held {
                number: 0,
                key: Some(key),
                pauses: false,
                asked: true,
                called: false,
                changes: send,
            }) {
                let _ = before.changes.send(CLOSE);
            }
        } else {
            let _ = send.send(change); // only to say why nobody listens
        }
        Some(Order::Begin {
            key,
            changes,
            since: Instant::now(),
        })
    }

    /// Nothing if someone holds a key right now, or it listens already.
    pub fn hands_free(&self, asked: bool) -> Option<Order> {
        self.without_key(asked, false)
    }

    /// The same because of the name.
    pub fn called(&self) -> Option<Order> {
        self.without_key(true, true)
    }

    pub fn was_called(&self) -> bool {
        self.current().as_ref().is_some_and(|held| held.called)
    }

    fn without_key(&self, asked: bool, called: bool) -> Option<Order> {
        let mut current = self.current();
        match current.take_if(|held| held.pauses) {
            Some(waits) => {
                let _ = waits.changes.send(CLOSE); // this one begins at once
            }
            None => {
                if let Some(held) = &mut *current {
                    held.asked |= asked; // it may not have begun yet
                    held.called &= called;
                    return None;
                }
            }
        }
        let (send, changes) = channel();
        let number = 1 + self.number.fetch_add(1, Ordering::Relaxed);
        *current = Some(Held {
            number,
            key: None,
            pauses: false,
            asked,
            called,
            changes: send,
        });
        Some(Order::HandsFree {
            asked,
            changes,
            number,
        })
    }

    /// Ends it only if it is hands-free.
    pub fn rest(&self) {
        let held = self.current().take_if(|held| held.key.is_none());
        if let Some(held) = held {
            let _ = held.changes.send(CLOSE);
        }
    }

    /// Whether this one only waits until it can listen again.
    pub fn pauses(&self, number: u64, pauses: bool) {
        if let Some(held) = self.current().as_mut().filter(|it| it.number == number) {
            held.pauses = pauses;
        }
    }

    /// Whether somebody has clicked since this one was ordered. If not, it makes room at once, so that the next click begins anew.
    pub fn is_asked(&self, number: u64) -> bool {
        let mut current = self.current();
        let is_this = |held: &Held| held.number == number;
        current.take_if(|held| is_this(held) && !held.asked);
        current.as_ref().is_some_and(is_this)
    }

    /// This one has ended by itself, so that it can begin again. By now the next one may be there.
    pub fn is_done(&self, number: u64) {
        let held = self.current().take_if(|held| held.number == number);
        if let Some(held) = held {
            let _ = held.changes.send(CLOSE);
        }
    }

    pub fn stop(&self) {
        if let Some(held) = self.current().take() {
            let _ = held.changes.send(CLOSE);
        }
    }

    fn current(&self) -> MutexGuard<'_, Option<Held>> {
        lock(&self.held)
    }
}
