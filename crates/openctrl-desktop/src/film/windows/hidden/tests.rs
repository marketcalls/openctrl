use super::super::corners::Corners;
use super::super::pace::Pace;
use super::super::veil::Veil;
use super::*;
use openctrl_core::film::{Check, Guard, Kept};
use openctrl_core::screen::Unreadable;
use openctrl_core::screen::{Place, Running};
use std::time::Duration;

const DISPLAY: Area = Area {
    left: -1_920,
    top: 0,
    right: 0,
    bottom: 1_080,
};

fn at(left: i32, top: i32, width: i32, height: i32) -> Area {
    Area {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

fn place(area: Area) -> Place {
    Place {
        x: area.left as f32,
        y: area.top as f32,
        width: area.width() as f32,
        height: area.height() as f32,
    }
}

fn seen(number: u64, app: &str, area: Area) -> Seen {
    Seen {
        window: ShownWindow {
            number,
            app: Running {
                name: app.into(),
                id: format!("{}.exe", app.to_lowercase()),
                pid: number as u32,
            },
            title: app.into(),
            place: place(area),
            is_beside: false,
        },
        area,
        is_solid: true,
        is_secondary: false,
        factor: 1.0,
        is_unknown: false,
        shows_others: false,
    }
}

fn rules(hidden: &[&str]) -> Rules {
    Rules {
        hidden: hidden.iter().map(ToString::to_string).collect(),
        agent: None,
    }
}

fn display() -> Recorded {
    Recorded {
        of: Of::Area(place(DISPLAY)),
        area: DISPLAY,
        was: None,
        shows_others: false,
    }
}

fn window(number: u64) -> Recorded {
    Recorded {
        of: Of::Window(number),
        ..display()
    }
}

fn all(seen: Vec<Seen>) -> All {
    All {
        seen,
        ..All::default()
    }
}

/// So much of it has to be painted over.
fn covered(found: &[Veiled], number: u64) -> Option<i32> {
    let found = found.iter().find(|it| it.number == number)?;
    Some(found.seen.iter().map(|it| it.width() * it.height()).sum())
}

#[test]
fn a_hidden_app_is_covered_where_one_sees_it() {
    let diary = seen(1, "Diary", at(-1_000, 100, 400, 400));
    let notes = seen(2, "Notes", at(-1_800, 100, 300, 300));
    let rules = rules(&["diary.exe"]);
    let both = all(vec![diary.clone(), notes.clone()]);
    let (found, is_unsure) = hidden(&rules, &display(), &both);
    assert_eq!(covered(&found, 1), Some(160_000), "{found:?}");
    assert_eq!(found.len(), 1);
    assert!(!is_unsure);
    // Something large over it, and then it is still there.
    let over = seen(3, "Mail", at(-1_100, 0, 900, 900));
    let (found, _) = hidden(&rules, &display(), &all(vec![over, diary, notes]));
    assert_eq!(covered(&found, 1), Some(0), "{found:?}");
}

#[test]
fn what_is_on_another_display_does_not_count() {
    let diary = seen(1, "Diary", at(200, 100, 400, 400));
    let (found, _) = hidden(&rules(&["diary.exe"]), &display(), &all(vec![diary]));
    assert_eq!(found, []);
}

#[test]
fn a_password_manager_is_covered_although_nobody_has_hidden_anything() {
    let keys = Seen {
        window: ShownWindow {
            app: Running {
                name: "Passwords".into(),
                id: "com.apple.Passwords".into(),
                pid: 4,
            },
            ..seen(4, "Passwords", at(-900, 0, 500, 500)).window
        },
        ..seen(4, "Passwords", at(-900, 0, 500, 500))
    };
    let (found, _) = hidden(&rules(&[]), &display(), &all(vec![keys]));
    assert_eq!(covered(&found, 4), Some(250_000), "{found:?}");
}

#[test]
fn nobody_knows_yet_whose_window_it_is() {
    let new = Seen {
        is_unknown: true,
        ..seen(5, "", at(-900, 0, 100, 100))
    };
    let (found, _) = hidden(&rules(&[]), &display(), &all(vec![new]));
    assert_eq!(covered(&found, 5), Some(10_000), "{found:?}");
}

#[test]
fn a_page_that_the_person_has_hidden_is_covered() {
    let browser = seen(6, "Browser", at(-1_500, 0, 800, 600));
    let with = |address: Result<&str, Unreadable>| All {
        pages: vec![(6, address.map(Into::into))],
        ..all(vec![browser.clone()])
    };
    let rules = rules(&["bank.example.com"]);
    let (found, _) = hidden(
        &rules,
        &display(),
        &with(Ok("https://bank.example.com/accounts")),
    );
    assert_eq!(covered(&found, 6), Some(480_000), "{found:?}");
    let (found, _) = hidden(&rules, &display(), &with(Ok("https://news.example.com/")));
    assert_eq!(found, []);
    let (found, _) = hidden(&rules, &display(), &with(Err(Unreadable)));
    assert_eq!(covered(&found, 6), Some(480_000), "{found:?}");
}

#[test]
fn a_hidden_window_that_came_and_went_makes_everything_unsure() {
    let notes = seen(2, "Notes", at(-1_800, 100, 300, 300));
    let passed = |app: &str, area| All {
        passed: vec![seen(7, app, area)],
        ..all(vec![notes.clone()])
    };
    let rules = rules(&["diary.exe"]);
    let here = at(-500, 500, 100, 100);
    assert!(hidden(&rules, &display(), &passed("Diary", here)).1);
    assert!(!hidden(&rules, &display(), &passed("Mail", here)).1);
    let elsewhere = at(500, 500, 100, 100);
    assert!(!hidden(&rules, &display(), &passed("Diary", elsewhere)).1);
}

#[test]
fn a_window_that_moved_is_covered_wherever_it_was() {
    let (before, between, after) = (
        at(-1_900, 0, 100, 100),
        at(-1_000, 900, 100, 100),
        at(-500, 0, 100, 100),
    );
    let moved = All {
        passed: vec![seen(1, "Diary", between), seen(1, "Diary", after)],
        ..all(vec![seen(1, "Diary", after)])
    };
    let rules = rules(&["diary.exe"]);
    let (found, is_unsure) = hidden(&rules, &display(), &moved);
    assert!(!is_unsure, "it is still there");
    assert!(found[0].seen.contains(&between), "{found:?}");
    let mut veil = Veil::default();
    let first = hidden(&rules, &display(), &all(vec![seen(1, "Diary", before)]));
    veil.looked(Duration::from_secs(1), first.0, false).unwrap();
    let covered = veil.looked(Duration::from_millis(1_100), found, false);
    let covered = covered.unwrap();
    for place in [before, between, after] {
        let is_covered = |it: &Area| it.overlap(place) == Some(place);
        assert!(covered[0].seen.iter().any(is_covered), "{covered:?}");
    }
}

#[test]
fn only_the_window_itself_counts_if_it_is_recorded_alone() {
    let diary = seen(1, "Diary", at(-1_000, 100, 400, 400));
    let notes = seen(2, "Notes", at(-1_000, 100, 300, 300));
    let windows = all(vec![diary.clone(), notes]);
    let rules = rules(&["diary.exe"]);
    assert_eq!(hidden(&rules, &window(2), &windows).0, []);
    let (found, _) = hidden(&rules, &window(1), &windows);
    assert_eq!(found[0].seen, [EVERYTHING]);
}

/// The person goes to another virtual desktop. Windows hides the recorded window there, and can still give a picture of it.
#[test]
fn a_hidden_window_that_is_recorded_alone_stays_hidden_on_another_desktop() {
    // Windows does not call it the window of an app while nobody sees it, and only such a one is asked for its page.
    let away = |app: &str| {
        let mut window = seen(1, app, at(-1_000, 100, 400, 400));
        window.window.is_beside = true;
        window
    };
    let mail = seen(2, "Mail", at(-1_000, 100, 400, 400));
    let found = |app: &str, rules: &Rules, page: Option<Result<&str, Unreadable>>| {
        let all = all(vec![mail.clone()]);
        let mut all = all.with_recorded(Of::Window(1), |_| Some(away(app)));
        assert!(
            all.seen
                .iter()
                .any(|it| it.window.number == 1 && !it.window.is_beside)
        );
        all.pages = page.into_iter().map(|it| (1, it.map(Into::into))).collect();
        hidden(rules, &window(1), &all).0
    };
    let everything = [Veiled {
        number: 1,
        seen: vec![EVERYTHING],
    }];
    let rules = rules(&["diary.exe", "bank.example.com"]);
    assert_eq!(found("Diary", &rules, None), everything);
    assert_eq!(
        found("Notes", &rules, None),
        [],
        "nobody has hidden this one"
    );
    for page in [Ok("https://bank.example.com/"), Err(Unreadable)] {
        assert_eq!(found("Browser", &rules, Some(page)), everything);
    }
    let news = Some(Ok("https://news.example.com/"));
    assert_eq!(found("Browser", &rules, news), []);
}

#[test]
fn a_window_that_one_sees_is_looked_at_only_once() {
    let all = || all(vec![seen(1, "Diary", at(-1_000, 100, 400, 400))]);
    let nobody = |_| panic!("everything about it is known");
    for of in [Of::Window(1), Of::Screen] {
        assert_eq!(all().with_recorded(of, nobody).seen.len(), 1);
    }
}

/// From Windows 11 24H2 on, the pictures of a window also show the menus and dialogs over it, and these can belong to another app.
#[test]
fn a_hidden_dialog_over_the_recorded_window_is_covered() {
    let with_others = Recorded {
        shows_others: true,
        ..window(2)
    };
    let notes = seen(2, "Notes", at(-1_000, 100, 300, 300));
    let dialog = Seen {
        is_secondary: true,
        ..seen(1, "Diary", at(-900, 100, 400, 400))
    };
    // What covers it on the screen is not in the picture.
    let over = seen(3, "Mail", at(-1_100, 0, 900, 900));
    let rules = rules(&["diary.exe"]);
    let found = |windows: [&Seen; 3]| {
        let windows = windows.map(Clone::clone).to_vec();
        hidden(&rules, &with_others, &all(windows)).0
    };
    let covers = found([&over, &dialog, &notes]);
    assert_eq!(covered(&covers, 1), Some(160_000), "{covers:?}");
    assert_eq!(found([&over, &notes, &dialog]), [], "it is behind it");
    let usual = Seen {
        is_secondary: false,
        ..dialog.clone()
    };
    assert_eq!(
        found([&over, &usual, &notes]),
        [],
        "such a window is not shown"
    );
    // While the recorded one is put away, nobody knows what lies over it.
    let without = hidden(&rules, &with_others, &all(vec![over, dialog])).0;
    assert_eq!(without.len(), 1, "{without:?}");
}

/// Its pictures come a little later than Windows says where it is, and the dialog does not move with it. So nobody knows where in them
/// the dialog is.
#[test]
fn a_recorded_window_that_moves_below_a_hidden_dialog_is_in_no_picture() {
    let notes = |left| seen(2, "Notes", at(left, 100, 600, 600));
    let dialog = |left| Seen {
        is_secondary: true,
        ..seen(1, "Diary", at(left, 200, 100, 100))
    };
    let look = |was: i32, now: i32, passed: &[i32], dialog: Seen| {
        let recorded = Recorded {
            shows_others: true,
            was: Some(at(was, 100, 600, 600)),
            ..window(2)
        };
        let all = All {
            passed: passed.iter().map(|it| notes(*it)).collect(),
            ..all(vec![dialog, notes(now)])
        };
        let (found, is_unsure) = hidden(&rules(&["diary.exe"]), &recorded, &all);
        assert_eq!(found.len(), 1);
        is_unsure
    };
    let inside = || dialog(-900);
    assert!(look(-1_000, -1_040, &[], inside()));
    assert!(look(-1_000, -1_000, &[-1_040], inside()), "there and back");
    assert!(!look(-1_000, -1_000, &[], inside()), "it stands still");
    assert!(!look(-1_000, -1_000, &[-1_000], inside()));
    let was_inside = dialog(-1_030);
    assert!(look(-1_100, -900, &[], was_inside), "it is beside it now");
    assert!(!look(-1_000, -1_040, &[], dialog(-300)), "far away from it");
}

#[test]
fn small_pictures_of_hidden_windows_are_covered() {
    let switcher = Seen {
        shows_others: true,
        ..seen(9, "Explorer", at(-1_500, 300, 1_000, 400))
    };
    let diary = seen(1, "Diary", at(-1_000, 100, 400, 400)).window;
    let notes = seen(2, "Notes", at(-1_000, 100, 400, 400)).window;
    let browser = seen(3, "Browser", at(-1_000, 100, 400, 400)).window;
    let with = |elsewhere: &ShownWindow| All {
        elsewhere: vec![elsewhere.clone()],
        ..all(vec![switcher.clone()])
    };
    let hides = rules(&["diary.exe"]);
    let (found, _) = hidden(&hides, &display(), &with(&diary));
    assert_eq!(covered(&found, 9), Some(400_000), "{found:?}");
    assert_eq!(found.len(), 1, "the other one is not on the screen");
    assert_eq!(hidden(&hides, &display(), &with(&notes)).0, []);
    // Nobody can read the address of a page that one does not see.
    let of_browser = All {
        pages: vec![(3, Err(Unreadable))],
        ..with(&browser)
    };
    let (found, _) = hidden(&hides, &display(), &of_browser);
    assert_eq!(covered(&found, 9), Some(400_000), "{found:?}");
    assert_eq!(hidden(&rules(&[]), &display(), &of_browser).0, []);
}

/// It could be the page of a password manager, and there is nothing else in the picture.
#[test]
fn a_browser_that_is_recorded_alone_goes_if_nobody_knows_its_page() {
    let of = |page: Result<&str, Unreadable>| {
        let all = All {
            seen: vec![seen(2, "Browser", at(-1_900, 20, 800, 600))],
            pages: vec![(2, page.map(Into::into))],
            ..All::default()
        };
        hidden(&rules(&[]), &window(2), &all).0
    };
    assert_eq!(of(Ok("https://news.example.com/")), []);
    assert_eq!(of(Err(Unreadable))[0].seen, [EVERYTHING]);
}

/// What the guard hears of it.
fn kept(it: Veiled) -> Kept {
    Kept {
        number: it.number,
        seen: it.seen.into_iter().map(place).collect(),
        is_doubtful: false,
    }
}

fn holds(cover: &Place, area: Place) -> bool {
    cover.x <= area.x
        && cover.y <= area.y
        && cover.x + cover.width >= area.x + area.width
        && cover.y + cover.height >= area.y + area.height
}

/// A hidden window opens, is dragged around and closes, and the pictures show it a little later than Windows says it, as in real life.
/// Whatever gets into the video, the window is covered in it.
#[test]
fn no_picture_shows_a_hidden_window_that_opens_moves_and_closes() {
    /// So long a picture can still show what was before.
    const LAG: u64 = 120;
    let path = |ms: u64| -> Option<Area> {
        let t = ms as i32;
        match ms {
            0..2_000 | 6_000.. => None,
            2_000..3_000 => Some(at(-1_500, 100, 300, 200)),
            // In a wide circle, so that the straight way between two looks would miss it.
            3_000..5_000 => {
                let turn = f64::from(t - 3_000) / 250.0;
                let (x, y) = ((turn.cos() - 1.0) * 400.0, turn.sin() * 300.0);
                Some(at(-1_500 - x as i32, 400 + y as i32, 300, 200))
            }
            _ => Some(at(-700, 500, 300, 200)),
        }
    };
    let rules = rules(&["diary.exe"]);
    let window = |ms| path(ms).map(|area| seen(1, "Diary", area));
    let mut veil = Veil::default();
    let mut guard = Guard::new(1_000);
    let (mut allowed, mut last_look) = (Vec::new(), 0);
    let mut of_picture = 0;
    for ms in (0..8_000).step_by(5) {
        let now = Duration::from_millis(ms);
        if ms % 33 < 5 {
            of_picture += 1;
            guard.add(now, now, Vec::new(), ms);
        }
        // Not quite regular, as on a busy computer.
        if ms >= last_look + 90 + ms % 7 * 20 {
            let passed = (last_look..ms).step_by(5).filter_map(window).collect();
            let all = All {
                seen: window(ms).into_iter().collect(),
                passed,
                ..All::default()
            };
            let (found, is_unsure) = hidden(&rules, &display(), &all);
            last_look = ms;
            match veil.looked(now, found, is_unsure) {
                Some(found) => {
                    allowed.extend(guard.checked(Check {
                        from: now,
                        to: now,
                        hidden: found.into_iter().map(kept).collect(),
                    }));
                }
                None => guard.unknown(),
            }
        }
    }
    println!("{} of {of_picture} pictures got in", allowed.len());
    assert!(allowed.len() * 2 > of_picture, "{}", allowed.len());
    for picture in &allowed {
        for shown in [picture.frame.saturating_sub(LAG), picture.frame] {
            let Some(area) = path(shown).map(place) else {
                continue;
            };
            assert!(
                picture.cover.iter().any(|it| holds(it, area)),
                "picture of {} ms shows the window as at {shown} ms: {area:?} {:?}",
                picture.frame,
                picture.cover
            );
        }
    }
}

/// The person drags the recorded window around below a hidden dialog, which stays where it is. The pictures come later than Windows says
/// where the window is, and for a while there are no new ones at all. Whatever gets into the video, the dialog is covered in it.
#[test]
fn no_picture_shows_a_hidden_dialog_while_the_recorded_window_moves() {
    const DIALOG: Area = Area {
        left: -900,
        top: 200,
        right: -800,
        bottom: 300,
    };
    let corner = |ms: u64| match ms {
        0..2_000 => (-1_000, 100),
        2_000..3_000 => {
            let turn = (ms - 2_000) as f64 / 250.0;
            let (x, y) = ((turn.cos() - 1.0) * 80.0, turn.sin() * 60.0);
            (-1_000 - x as i32, 100 + y as i32)
        }
        // And then in jumps.
        _ => (-1_000 + 40 * (ms / 1_100 % 2) as i32, 100),
    };
    let notes = |ms| seen(2, "Notes", at(corner(ms).0, corner(ms).1, 600, 600));
    let dialog = Seen {
        is_secondary: true,
        ..seen(1, "Diary", DIALOG)
    };
    /// So long somebody reads the addresses of pages, after seeing where all windows are.
    const LOOKS: u64 = 60;
    // How long a picture is on its way, and when nothing on the window changes.
    let lag = |ms: u64| 30 + ms / 33 % 5 * 50;
    let is_quiet = |ms: u64| (4_700..5_600).contains(&ms);
    let milli = Duration::from_millis;
    let rules = rules(&["diary.exe"]);
    let (mut veil, mut guard, mut pace) = (Veil::default(), Guard::new(1_000), Pace::new(30));
    let (mut corners, mut given, mut drawn) = (Corners::default(), None, 0);
    let (mut allowed, mut count) = (Vec::new(), 0);
    let (mut was, mut last_look, mut stirred) = (None, 0, 0);
    let mut looked = None;
    for ms in (0..20_000).step_by(5) {
        let now = milli(ms);
        if let Some((_, found)) = looked.take_if(|it: &mut (u64, _)| it.0 + LOOKS <= ms) {
            match found {
                Some(found) => allowed.extend(guard.checked(Check {
                    from: milli(last_look),
                    to: now,
                    hidden: Vec::into_iter(found).map(kept).collect(),
                })),
                None => guard.unknown(),
            }
        }
        corners.read(now, corner(ms));
        let composed = (0..=ms).rev().step_by(5).take(60);
        let mut composed = composed.filter(|it| it % 33 < 5 && !is_quiet(*it));
        let newest = composed.find(|it| it + lag(*it) <= ms).unwrap_or(drawn);
        let is_again = newest <= drawn;
        if !is_again || given != Some(corner(ms)) && drawn > stirred {
            drawn = newest.max(drawn);
            let time = match is_again {
                true => pace.time_again(now),
                false => pace.time(milli(drawn), now),
            };
            let moment = if is_again { time } else { milli(drawn) };
            given = corners.at(moment);
            count += 1;
            guard.add(time, time, Vec::new(), (drawn, given.unwrap()));
        }
        if ms < last_look + 90 + ms % 7 * 20 {
            continue;
        }
        let recorded = Recorded {
            shows_others: true,
            was,
            ..window(2)
        };
        let all = All {
            passed: (last_look..ms).step_by(5).map(notes).collect(),
            ..all(vec![dialog.clone(), notes(ms)])
        };
        let (found, is_unsure) = hidden(&rules, &recorded, &all);
        (was, last_look) = (Some(notes(ms).area), ms);
        if is_unsure {
            stirred = ms + 100;
        }
        looked = Some((ms, veil.looked(now, found, is_unsure)));
    }
    println!("{} of {count} pictures got in", allowed.len());
    assert!(allowed.len() * 3 > count, "{}", allowed.len());
    for picture in &allowed {
        let (composed, given) = picture.frame;
        let real = corner(composed);
        // So far from where it really is in this picture everything is that belongs to the screen.
        let (right, down) = ((given.0 - real.0) as f32, (given.1 - real.1) as f32);
        let mut in_picture = place(DIALOG);
        in_picture.x += right;
        in_picture.y += down;
        assert!(
            picture.cover.iter().any(|it| holds(it, in_picture)),
            "the picture of {composed} ms is {right} and {down} beside its place: {:?}",
            picture.cover
        );
    }
}

/// A password manager that does not answer any more. Windows puts a copy of its window there, which belongs to Windows itself.
#[test]
fn the_copy_of_a_window_that_hangs_stays_covered_as_long_as_it_is_there() {
    let seconds = Duration::from_secs;
    let (nobody, windows) = (Running::default(), seen(1, "dwm", DISPLAY).window.app);
    for known_for in [0, 4, 6, 600].map(seconds) {
        assert!(is_unknown("Ghost", &nobody, known_for));
        assert!(is_unknown("Ghost", &windows, known_for));
    }
    // Every other window that nobody knows is only one of an app that is starting.
    assert!(is_unknown("Window", &nobody, seconds(4)));
    assert!(!is_unknown("Window", &nobody, seconds(6)));
    assert!(!is_unknown("Window", &windows, seconds(0)));
}
