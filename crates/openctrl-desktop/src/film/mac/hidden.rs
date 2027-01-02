//! Which windows must not be in the video, out of what the system says about all of them. The rules are those of the core. Only
//! computes.

use crate::film::pages::Page;
use crate::seen::page::overlap;
use openctrl_core::film::{Kept, must_be_hidden, must_be_hidden_alone};
use openctrl_core::safety::Rules;
use openctrl_core::screen::{Look, Place, Running, Window};
use openctrl_core::taking::{Of, Shown, ShownWindow};
use std::collections::BTreeMap;

/// All windows at one moment.
#[derive(Clone, Debug, Default)]
pub(super) struct All {
    /// Of openctrl itself. They are kept out whatever the rules say.
    pub own: Vec<(u64, Place)>,
    /// On the screen, from the front to the back. Before them are those that came and went since the last look.
    pub shown: Vec<ShownWindow>,
    /// What lies above and below them, see [`Shown::around`].
    pub around: Vec<ShownWindow>,
    /// What the browsers among them show.
    pub pages: Vec<Page>,
    /// Those that nobody sees now, because they are on another desktop, put away or not open yet.
    pub others: Vec<(u64, Running)>,
}

impl All {
    /// A window that is recorded alone can go on giving pictures where nobody sees it, such as on another desktop. So it counts like
    /// one that is seen.
    pub fn with_recorded(mut self, of: Of) -> All {
        let is_it = |number: u64| of == Of::Window(number);
        let is_shown = self.shown.iter().any(|it| is_it(it.number));
        let other = self.others.iter().position(|it| is_it(it.0));
        if let Some(at) = other.filter(|_| !is_shown) {
            let (number, app) = self.others.swap_remove(at);
            self.shown.push(ShownWindow {
                number,
                app,
                title: String::new(),
                place: Place::default(),
                is_beside: false,
            });
        }
        self
    }
}

/// So large that nothing of a picture is left.
const EVERYTHING: Place = Place {
    x: -1.0e9,
    y: -1.0e9,
    width: 2.0e9,
    height: 2.0e9,
};

/// What [`Lookout::look`](crate::film::source::Lookout::look) gives back. `place` is what is recorded.
pub(super) fn must_go(rules: &Rules, of: Of, place: Place, all: All) -> Vec<Kept> {
    let shown = Shown {
        windows: all.shown,
        around: all.around,
        ..Shown::default()
    };
    let look = look(&shown.windows, all.pages);
    let numbers = must_be_hidden(rules, &shown, Some(&look));
    if let Of::Window(number) = of {
        // Its own page is the only one in the look.
        let of_page = look.others.iter();
        let of_page = of_page.filter(|it| must_be_hidden_alone(rules, it));
        let of_page: Vec<&Window> = of_page.collect();
        let goes = numbers.contains(&number) || !of_page.is_empty();
        let is_unknown = |it: &&Window| matches!(it.address, Some(Err(_)));
        let kept = || Kept {
            number,
            seen: vec![EVERYTHING],
            is_doubtful: !of_page.is_empty() && of_page.iter().all(is_unknown),
        };
        return goes.then(kept).into_iter().collect();
    }
    let seen = |it: Place| overlap(it, place).into_iter().collect();
    let hidden = shown.windows.iter().chain(&shown.around);
    let hidden = hidden.filter(|it| numbers.contains(&it.number));
    let hidden = hidden.map(|it| (it.number, it.place));
    let all_seen = all
        .own
        .into_iter()
        .chain(hidden)
        .map(|(number, place)| Kept {
            number,
            seen: seen(place),
            is_doubtful: false,
        });
    let not_seen = of_hidden_apps(rules, all.others)
        .into_iter()
        .map(|number| Kept {
            number,
            seen: Vec::new(),
            is_doubtful: false,
        });
    all_seen.chain(not_seen).collect()
}

/// As the core wants it: the windows with a page, and where they are.
fn look(shown: &[ShownWindow], pages: Vec<Page>) -> Look {
    let window = |(number, address)| {
        let window = shown.iter().find(|it| it.number == number)?;
        Some(Window {
            app: window.app.clone(),
            title: window.title.clone(),
            place: window.place,
            address: Some(address),
            ..Window::default()
        })
    };
    Look {
        others: pages.into_iter().filter_map(window).collect(),
        ..Look::default()
    }
}

/// Nobody sees these windows, so only their app counts, and one question for each app is enough.
fn of_hidden_apps(rules: &Rules, others: Vec<(u64, Running)>) -> Vec<u64> {
    let mut apps: BTreeMap<u32, &Running> = BTreeMap::new();
    for (_, app) in &others {
        apps.entry(app.pid).or_insert(app);
    }
    let shown = Shown {
        windows: apps
            .into_iter()
            .map(|(pid, app)| ShownWindow {
                number: pid.into(),
                app: app.clone(),
                title: String::new(),
                place: Place::default(),
                is_beside: false,
            })
            .collect(),
        ..Shown::default()
    };
    let hidden = must_be_hidden(rules, &shown, None);
    let of_hidden = others.iter().filter(|it| hidden.contains(&it.1.pid.into()));
    of_hidden.map(|it| it.0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::pages::{Browser, Known};
    use crate::mac::system::Listed;
    use crate::mac::taking::shown;
    use openctrl_core::film::{Check, Guard};
    use openctrl_core::screen::Unreadable;
    use std::time::{Duration, Instant};

    const PLACE: Place = Place {
        x: 100.0,
        y: 100.0,
        width: 800.0,
        height: 600.0,
    };

    fn at(x: f32, y: f32) -> Place {
        Place {
            x,
            y,
            width: 200.0,
            height: 100.0,
        }
    }

    fn app(name: &str, pid: u32) -> Running {
        Running {
            name: name.into(),
            id: format!("com.example.{}", name.to_lowercase()),
            pid,
        }
    }

    fn window(number: u64, app: Running, place: Place) -> ShownWindow {
        ShownWindow {
            number,
            title: app.name.clone(),
            app,
            place,
            is_beside: false,
        }
    }

    fn rules(hidden: &[&str]) -> Rules {
        Rules {
            hidden: hidden.iter().map(ToString::to_string).collect(),
            agent: None,
        }
    }

    fn numbers(kept: &[Kept]) -> Vec<u64> {
        let mut numbers: Vec<u64> = kept.iter().map(|it| it.number).collect();
        numbers.sort_unstable();
        numbers
    }

    /// A diary that the person hid, notes, and a window of openctrl.
    fn all() -> All {
        All {
            own: vec![(1, at(700.0, 110.0))],
            shown: vec![
                window(7, app("Diary", 30), at(50.0, 200.0)),
                window(8, app("Notes", 40), at(300.0, 200.0)),
            ],
            others: vec![
                (70, app("Diary", 30)),
                (80, app("Notes", 40)),
                (90, app("Mail", 50)),
            ],
            ..All::default()
        }
    }

    #[test]
    fn hidden_apps_and_openctrl_go_with_all_their_windows() {
        let kept = must_go(&rules(&["com.example.diary"]), Of::Screen, PLACE, all());
        assert_eq!(numbers(&kept), [1, 7, 70], "{kept:?}");
        let of = |number| &kept.iter().find(|it| it.number == number).unwrap().seen;
        let inside = Place {
            x: 100.0,
            y: 200.0,
            width: 150.0,
            height: 100.0,
        };
        assert_eq!(*of(7), [inside], "only what is in the picture");
        assert_eq!(*of(1), [at(700.0, 110.0)]);
        assert!(of(70).is_empty(), "nobody sees it yet");
        let kept = must_go(&rules(&[]), Of::Screen, PLACE, all());
        assert_eq!(numbers(&kept), [1]);
    }

    /// A diary that is only a symbol in the menu bar, with a panel that opens under it, and that puts a note on the desktop.
    #[test]
    fn a_hidden_app_goes_from_every_level() {
        let listed = |number, pid, layer| Listed {
            number,
            pid,
            layer,
            place: at(200.0, 150.0),
        };
        let list = [
            listed(1, 30, 25),
            listed(2, 40, 25), // the symbol of the notes, and the bar itself
            listed(3, 9, 24),
            listed(4, 30, 20),
            listed(5, 40, 0),
            listed(6, 30, -2_147_483_603),
            listed(7, 9, -2_147_483_623),
        ];
        let name = |pid| match pid {
            30 => app("Diary", pid),
            40 => app("Notes", pid),
            _ => app("System", pid),
        };
        let shown = shown(list.map(|it| (it, String::new())), name);
        assert_eq!(shown.windows.len(), 1, "nobody calls the others windows");
        let all = All {
            shown: shown.windows,
            around: shown.around,
            ..All::default()
        };
        let diary = rules(&["com.example.diary"]);
        let kept = must_go(&diary, Of::Screen, PLACE, all.clone());
        assert_eq!(numbers(&kept), [1, 4, 6]);
        assert!(kept.iter().all(|it| it.seen == [at(200.0, 150.0)]));
        assert!(must_go(&rules(&[]), Of::Screen, PLACE, all).is_empty());
    }

    /// The system is to leave it out before it comes into the picture.
    #[test]
    fn one_beside_the_picture_goes_too_and_covers_nothing() {
        let all = All {
            shown: vec![window(7, app("Diary", 30), at(2_000.0, 0.0))],
            ..All::default()
        };
        let kept = must_go(&rules(&["com.example.diary"]), Of::Area(PLACE), PLACE, all);
        assert_eq!(numbers(&kept), [7]);
        assert!(kept[0].seen.is_empty());
    }

    #[test]
    fn a_hidden_page_takes_its_menus_along_and_no_other_window() {
        let browser = || app("Browser", 60);
        let menu = ShownWindow {
            is_beside: true,
            ..window(5, browser(), at(150.0, 150.0))
        };
        let all = All {
            shown: vec![
                menu,
                window(6, browser(), at(150.0, 200.0)),
                window(7, browser(), at(500.0, 300.0)),
            ],
            pages: vec![
                (6, Ok("https://private.example.com/a".into())),
                (7, Ok("https://example.org/".into())),
            ],
            ..All::default()
        };
        let hidden = rules(&["private.example.com"]);
        let kept = must_go(&hidden, Of::Screen, PLACE, all.clone());
        assert_eq!(numbers(&kept), [5, 6]);
        let unreadable = All {
            pages: vec![(6, Err(Unreadable)), (7, Ok("https://example.org/".into()))],
            ..all
        };
        let kept = must_go(&hidden, Of::Screen, PLACE, unreadable.clone());
        assert_eq!(numbers(&kept), [5, 6]);
        let kept = must_go(&rules(&[]), Of::Screen, PLACE, unreadable);
        assert!(kept.is_empty(), "half of the screen would be missing");
    }

    /// A window that is recorded alone is the only one in its pictures. If it has to go itself, nothing of them may be left.
    #[test]
    fn a_window_that_is_recorded_alone_goes_as_a_whole_or_not_at_all() {
        let hidden = rules(&["com.example.diary"]);
        assert_eq!(must_go(&hidden, Of::Window(8), PLACE, all()), []);
        let kept = must_go(&hidden, Of::Window(7), PLACE, all());
        assert_eq!(numbers(&kept), [7]);
        let seen = kept[0].seen[0];
        assert!(seen.x < -1.0e6 && seen.x + seen.width > 1.0e6, "{seen:?}");
        assert!(seen.y < -1.0e6 && seen.y + seen.height > 1.0e6, "{seen:?}");
    }

    /// It could be the page of a password manager, and there is nothing else in the picture.
    #[test]
    fn a_browser_that_is_recorded_alone_goes_if_nobody_knows_its_page() {
        let of = |page: Result<&str, Unreadable>| {
            let all = All {
                pages: vec![(8, page.map(Into::into))],
                ..all()
            };
            numbers(&must_go(&rules(&[]), Of::Window(8), PLACE, all))
        };
        assert!(of(Ok("https://example.org/")).is_empty());
        assert_eq!(of(Err(Unreadable)), [8]);
    }

    /// What is in the video at these moments of a browser that is recorded alone: nothing, the picture or a cover. The same picture comes
    /// again and again, because nothing moves on the page.
    #[test]
    fn a_page_that_stands_still_is_seen_again_after_its_browser_was_slow() {
        let (began, milli) = (Instant::now(), Duration::from_millis);
        let browser = Browser {
            window: window(8, app("Browser", 40), PLACE),
            is_in_front: true,
        };
        let (mut known, mut guard) = (Known::new(PLACE), Guard::new(9));
        let (mut open, mut covered) = (Vec::new(), Vec::new());
        for now in (0..9_000).step_by(100) {
            let answer =
                (!(1_000..3_000).contains(&now)).then(|| Ok("https://example.org/".into()));
            guard.add(milli(now), milli(0), Vec::new(), now);
            let Some(pages) = known.hear(began + milli(now), &browser, false, answer) else {
                guard.unknown();
                continue;
            };
            let all = All {
                shown: vec![browser.window.clone()],
                pages: pages.into_iter().map(|it| (8, it)).collect(),
                ..All::default()
            };
            let hidden = must_go(&rules(&[]), Of::Window(8), PLACE, all);
            let (from, to) = (milli(now + 10), milli(now + 15));
            for it in guard.checked(Check { from, to, hidden }) {
                match it.cover.is_empty() {
                    true => open.push(it.frame),
                    false => covered.push(it.frame),
                }
            }
        }
        println!("covered: {covered:?}");
        assert!(covered.iter().all(|it| (1_900..4_100).contains(it)));
        assert!(
            !open.iter().any(|it| (1_000..4_000).contains(it)),
            "{open:?}"
        );
        assert!(open.contains(&900) && open.contains(&8_900), "{open:?}");
    }

    /// The browser says the new address at once, and paints the new page a little later. Nobody sees the one before in the video, also if
    /// the browser takes very long and the system gives the old picture again and again meanwhile.
    #[test]
    fn a_hidden_page_that_was_left_is_in_no_picture_until_the_next_one_is_painted() {
        let (began, hides) = (Instant::now(), rules(&["private.example.com"]));
        let milli = Duration::from_millis;
        // Something else can move on it all the time, such as a sign that it loads.
        for (paints, moves) in [(1_000, false), (1_300, true), (4_000, false)] {
            let browser = Browser {
                window: window(8, app("Browser", 40), PLACE),
                is_in_front: true,
            };
            let mut known = Known::new(PLACE);
            let (mut guard, mut allowed) = (Guard::new(9), Vec::new());
            for now in (0..7_000).step_by(10) {
                let is_new = moves || now >= paints;
                if now % 30 == 0 && (is_new || now % 420 == 0) {
                    let drawn = if is_new { now } else { 0 };
                    guard.add(milli(now), milli(drawn), Vec::new(), now >= paints);
                }
                if now % 100 != 0 {
                    continue;
                }
                let address = match now {
                    ..1_000 => "https://private.example.com/a",
                    _ => "https://example.org/",
                };
                let answer = Some(Ok(address.to_string()));
                let heard = known.hear(began + milli(now), &browser, true, answer);
                let pages = heard.unwrap().into_iter().map(|it| (8, it)).collect();
                let all = All {
                    shown: vec![browser.window.clone()],
                    pages,
                    ..All::default()
                };
                let hidden = must_go(&hides, Of::Window(8), PLACE, all);
                allowed.extend(guard.checked(Check {
                    from: milli(now),
                    to: milli(now + 5),
                    hidden,
                }));
            }
            let (open, covered): (Vec<_>, Vec<_>) =
                allowed.into_iter().partition(|it| it.cover.is_empty());
            assert!(open.iter().all(|it| it.frame), "{paints}");
            assert!(!covered.is_empty() && !open.is_empty(), "{paints}");
            let first = open[0].at;
            println!("painted after {paints} ms, seen from {first:?} on");
            assert!(first < milli(paints.max(2_000) + 200), "{first:?}");
        }
    }

    /// It was hidden before, and goes to another desktop. Its last picture must not come back.
    #[test]
    fn a_window_that_is_recorded_alone_stays_hidden_on_another_desktop() {
        let of = |number, rules: &Rules, page: Option<Result<&str, Unreadable>>| {
            let of = Of::Window(number);
            let pages = page.map(|it| (number, it.map(Into::into)));
            let all = All {
                pages: pages.into_iter().collect(),
                ..all().with_recorded(of)
            };
            numbers(&must_go(rules, of, PLACE, all))
        };
        let diary = rules(&["com.example.diary"]);
        assert_eq!(of(70, &diary, None), [70]);
        assert!(of(80, &diary, None).is_empty() && of(8, &diary, None).is_empty());
        let page = rules(&["private.example.com"]);
        let last = Some(Ok("https://private.example.com/a"));
        assert_eq!(of(90, &page, last), [90]);
        assert!(of(90, &page, None).is_empty() && of(90, &rules(&[]), last).is_empty());
        let screen = all().with_recorded(Of::Screen);
        assert_eq!((screen.shown.len(), screen.others.len()), (2, 3));
    }
}
