//! Where the bar goes: to an edge or to another display because somebody says so, and wherever the person drags it.

use super::{Overlay, Slot};
use crate::panel::{self, Panel};
use crate::place::{self, Display, Edge, Over, SentOver};
use gpui::{Context, Pixels, Point};

impl Overlay {
    /// The bar keeps its corner while what is below it grows and shrinks.
    pub(super) fn place_again(&self, cx: &mut Context<Self>) {
        self.place_after(|_, _, _| {}, cx);
    }

    /// `change` gets the displays and says where the corner is from now on.
    pub(super) fn place_after(
        &self,
        change: impl FnOnce(&mut Overlay, &[Display], &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let window = this.update(cx, |this, _| match this.slot {
                Slot::Open { window, .. } => Some(window),
                _ => None,
            });
            let Ok(Some(window)) = window else { return };
            let panel = window.update(cx, |bar, window, _| (Panel::of(window), bar.size()));
            // Without a panel, as in tests, its place is worked out all the same.
            let Ok((panel, size)) = panel else { return };
            let place = this.update(cx, |this, cx| {
                let displays = panel::displays();
                let now = panel.as_ref().and_then(Panel::corner);
                this.notice_drag(now, &displays, cx);
                change(this, &displays, cx);
                let place = place::fit(&displays, this.corner, size);
                this.placed = place.origin;
                place
            });
            if let (Ok(place), Some(panel)) = (place, panel) {
                panel.place(place);
                panel.renew_shadow();
            }
        })
        .detach();
    }

    pub(super) fn send_to(
        &mut self,
        edges: &[Edge],
        displays: &[Display],
        pointer: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let sent = SentOver::now(cx);
        self.was_at = Some((self.corner, self.moved, sent));
        // Its first place is on the display with the pointer.
        if edges.is_empty() && sent.is_some() {
            SentOver::set(None, cx);
            (self.corner, self.moved) = (place::open_at(displays, pointer, None), None);
            return;
        }
        (self.corner, self.moved) = place::sent(displays, self.corner, edges);
    }

    pub(super) fn send_over(
        &mut self,
        over: Over,
        displays: &[Display],
        pointer: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(sent) = SentOver::to(displays, self.corner, over, pointer) else {
            if let Some(edge) = over.edge() {
                self.send_to(&[edge], displays, pointer, cx);
            }
            return;
        };
        self.was_at = Some((self.corner, self.moved, SentOver::now(cx)));
        SentOver::set(Some(sent), cx);
        self.corner = place::open_at(displays, sent.pointer(displays, pointer), self.moved);
    }

    pub(super) fn send_back(&mut self, cx: &mut Context<Self>) {
        if let Some((corner, moved, sent)) = self.was_at.take() {
            (self.corner, self.moved) = (corner, moved);
            SentOver::set(sent, cx);
        }
    }

    pub(super) fn says_that_there_is_one_display(&self, cx: &mut Context<Self>) {
        let Slot::Open { window, .. } = self.slot else {
            return;
        };
        cx.spawn(async move |_, cx| {
            let _ = window.update(cx, |bar, window, cx| bar.has_one_display(window, cx));
        })
        .detach();
    }

    /// Nobody tells when the person has pulled the bar elsewhere, so it is noticed by where the window is now.
    pub(super) fn notice_drag(
        &mut self,
        now: Option<Point<Pixels>>,
        displays: &[Display],
        cx: &mut Context<Self>,
    ) {
        if let Some(corner) = now.filter(|now| place::is_elsewhere(*now, self.placed)) {
            self.was_dragged(corner, displays, cx);
        }
    }

    pub(super) fn was_dragged(
        &mut self,
        corner: Point<Pixels>,
        displays: &[Display],
        cx: &mut Context<Self>,
    ) {
        (self.corner, self.placed) = (corner, corner);
        self.moved = place::moved(displays, corner);
        // Now the pointer is where they want it.
        SentOver::set(None, cx);
    }
}
