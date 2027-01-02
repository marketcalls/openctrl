//! Clicks: where on a control they go, and whether that place is still the one that was judged.

use super::super::aim;
use super::super::aside::Aside;
use super::super::desk::Desk;
use super::super::find::{Found, covered, switched_off, visible};
use super::super::input::{Button, clicks};
use super::super::picture;
use super::super::pixels::same_around;
use super::super::points::Scale;
use super::super::read::what_it_is;
use super::super::system;
use super::super::uia::Element;
use super::super::watch::listen;
use super::Done;
use openctrl_core::action::Click;
use openctrl_core::drawing::Spot;
use openctrl_core::screen::{Signal, Trouble};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;

/// How often to look at a place that seems to have changed, and how long a window gets to paint itself in between.
const LOOKS: usize = 4;
const PAINTS: Duration = Duration::from_millis(30);
/// Around a point that is clicked, in points.
const REACH: f32 = 24.0;

impl Desk {
    pub fn click_at(&mut self, found: &Found, (x, y): Spot, how: Click, signal: &Signal) -> Done {
        let window = found.window()?;
        let scale = system::scale(window);
        let place = scale.pixel(x, y);
        self.end_last_click(place, signal)?;
        let is_the_same = || self.is_the_same_at(found, found.hit.as_ref(), place);
        let (button, times) = match how {
            Click::Once => (Button::Left, 1),
            Click::Twice => (Button::Left, 2),
            Click::Right => (Button::Right, 1),
        };
        found.send(&[clicks(button, place, times)], is_the_same, signal)?;
        self.clicked = Some((Instant::now(), place));
        Ok(None)
    }

    /// Whether this pixel is still what was judged. `hit` is what was there.
    ///
    /// A window that is just painting itself is empty for a moment, so a difference is looked at again. The last look counts, and it
    /// is the one directly before the click.
    pub fn is_the_same_at(
        &self,
        found: &Found,
        hit: Option<&Element>,
        place: (i32, i32),
    ) -> Result<(), Trouble> {
        let window = found.window()?;
        let scale = system::scale(window);
        // A picture does not show everything that lies over something else.
        let look = || {
            hit.map_or(Ok(()), |it| self.reaches(found, it, place))?;
            self.looks_the_same(window, scale, place)
        };
        for _ in 1..LOOKS {
            match look() {
                Err(Trouble::Gone) => listen(PAINTS),
                answer => return answer,
            }
        }
        let last = look();
        if last == Err(Trouble::Gone) {
            let then = crate::windows::picture::POINTER.lock().unwrap().clone();
            eprintln!(
                "TRY pointer at the look {then:?}, now {:?}",
                super::super::post::pointer()
            );
            for (x, y) in then.into_iter().chain([(5, 5)]) {
                for wait in [0, 30, 60, 120, 240, 480] {
                    let _ =
                        super::super::post::post(&vec![super::super::input::Event::Move { x, y }]);
                    listen(Duration::from_millis(wait));
                    eprintln!(
                        "TRY with the pointer at {x} {y} for {wait} ms: {:?}",
                        self.looks_the_same(window, scale, place)
                    );
                }
            }
        }
        last
    }

    /// Whether the window still looks like in the last picture around this pixel.
    fn looks_the_same(
        &self,
        window: HWND,
        scale: Scale,
        (column, row): (i32, i32),
    ) -> Result<(), Trouble> {
        let no_picture = || Trouble::Failed("There is no picture of this place.".into());
        let newest = self.kept.back().ok_or_else(no_picture)?;
        let (before, area) = newest.pixels.as_ref().ok_or_else(no_picture)?;
        if !area.holds((column, row)) {
            return Err(no_picture());
        }
        let menus = super::super::window::popups(window);
        let began = Instant::now();
        let pointer = super::super::post::pointer();
        let now = picture::take(window, &menus, scale, Some(*area));
        let now = now.wait().ok_or_else(no_picture)?;
        let smaller = before.width as f32 / area.width().max(1) as f32;
        let at = |it: i32, from: i32| ((it - from) as f32 * smaller) as usize;
        let reach = (REACH * scale.factor * smaller) as usize;
        let is_same = same_around(
            before,
            &now.pixels,
            at(column, area.left),
            at(row, area.top),
            reach,
        );
        {
            let (cx, cy) = (at(column, area.left), at(row, area.top));
            let (mut all, mut changed, mut most) = (0, 0, [0u8; 3]);
            let mut colors = std::collections::BTreeMap::<(Vec<u8>, Vec<u8>), usize>::new();
            for y in cy.saturating_sub(reach)..(cy + reach + 1).min(before.height) {
                for x in cx.saturating_sub(reach)..(cx + reach + 1).min(before.width) {
                    let i = (y * before.width + x) * 4;
                    let (a, b) = (&before.bytes[i..i + 3], &now.pixels.bytes[i..i + 3]);
                    all += 1;
                    let off = (0..3).any(|it| a[it].abs_diff(b[it]) > 24);
                    changed += usize::from(off);
                    for it in 0..3 {
                        most[it] = most[it].max(a[it].abs_diff(b[it]));
                    }
                    *colors.entry((a.to_vec(), b.to_vec())).or_default() += 1;
                }
            }
            let mut colors: Vec<_> = colors.into_iter().filter(|it| it.0.0 != it.0.1).collect();
            colors.sort_by_key(|it| std::cmp::Reverse(it.1));
            colors.truncate(6);
            eprintln!(
                "TRY look: same {is_same}, {changed} of {all} changed, most {most:?}, place {column} {row}, pointer {pointer:?} then {:?}, took {:?}, colors {colors:?}",
                super::super::post::pointer(),
                began.elapsed()
            );
            if let Ok(folder) = std::env::var("RUNNER_TEMP") {
                let folder = std::path::Path::new(&folder).join("tried");
                let _ = std::fs::create_dir_all(&folder);
                static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
                let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let name = format!("{}-{n:02}-{is_same}", std::process::id());
                let _ = std::fs::write(
                    folder.join(format!("{name}-before.png")),
                    before.to_png().unwrap(),
                );
                let _ = std::fs::write(
                    folder.join(format!("{name}-now.png")),
                    now.pixels.to_png().unwrap(),
                );
            }
        }
        is_same.then_some(()).ok_or(Trouble::Gone)
    }

    /// The pixel in the middle of the part that can be seen, if a click there would reach it.
    pub fn middle_of(&self, found: &Found, element: &Element) -> Result<(i32, i32), Trouble> {
        let window = system::seen(found.window()?).ok_or(Trouble::Gone)?;
        let middle = visible(element, window)?.middle();
        self.reaches(found, element, middle).map(|()| middle)
    }

    /// Where a click on this control goes: its middle, or beside something else that is pressed there.
    pub fn spot_on(&self, found: &Found, element: &Element) -> Result<(i32, i32), Trouble> {
        let window = system::seen(found.window()?).ok_or(Trouble::Gone)?;
        let mut there = None;
        for spot in visible(element, window)?.spots() {
            match self.another_at(found, element, spot) {
                Ok(None) => return Ok(spot),
                Ok(name) => there = there.or(name),
                // Something lies over the middle.
                Err(trouble) if there.is_none() => return Err(trouble),
                Err(_) => {}
            }
        }
        Err(aim::lies_on_it(&there.unwrap_or_default()))
    }

    /// The name of something in this element that is pressed by itself and would get the click.
    fn another_at(
        &self,
        found: &Found,
        element: &Element,
        at: (i32, i32),
    ) -> Result<Option<String>, Trouble> {
        self.reaches(found, element, at)?;
        let _aside = Aside::new(found.window()?, &[at]);
        let hit = self.uia.at(at)?;
        if !self.uia.is_inside(&hit, element) {
            return Ok(None);
        }
        let scale = system::scale(found.window()?);
        let wanted = &found.control()?.name;
        let mut next = hit;
        while next != *element {
            let (role, name) = what_it_is(&next, scale);
            if aim::is_another(role, &name, wanted) {
                return Ok(Some(name));
            }
            let Some(above) = self.uia.parent(&next) else {
                break;
            };
            next = above;
        }
        Ok(None)
    }

    /// Whether a click at this pixel would go to it.
    pub fn reaches(&self, found: &Found, element: &Element, at: (i32, i32)) -> Result<(), Trouble> {
        let _aside = Aside::new(found.window()?, &[at]);
        let hit = self.uia.at(at)?;
        let is_it = self.uia.is_inside(&hit, element) || self.uia.is_inside(element, &hit);
        is_it.then_some(()).ok_or_else(covered)
    }

    pub fn click(&mut self, found: &Found, button: Button, times: usize, signal: &Signal) -> Done {
        if !found.control()?.enabled {
            return Err(switched_off());
        }
        let element = found.element()?;
        let spot = self.spot_on(found, element)?;
        self.end_last_click(spot, signal)?;
        let is_there = || match self.another_at(found, element, spot)? {
            Some(name) => Err(aim::lies_on_it(&name)),
            None => Ok(()),
        };
        found.send(&[clicks(button, spot, times)], is_there, signal)?;
        self.clicked = Some((Instant::now(), spot));
        Ok(None)
    }

    /// Waits until a click there is no second one of a double click. What is at that place can be something else afterwards.
    pub fn end_last_click(&mut self, at: (i32, i32), signal: &Signal) -> Result<(), Trouble> {
        // SAFETY: takes nothing and only reads a setting.
        let together = Duration::from_millis(u64::from(unsafe { GetDoubleClickTime() }));
        if let Some((last, place)) = self.clicked.take()
            && place.0.abs_diff(at.0) < 10
            && place.1.abs_diff(at.1) < 10
        {
            // Windows gives no sign for the end of that time.
            let end = last + together;
            while Instant::now() < end {
                signal.check()?;
                listen(
                    end.saturating_duration_since(Instant::now())
                        .min(Duration::from_millis(50)),
                );
            }
        }
        Ok(())
    }
}
