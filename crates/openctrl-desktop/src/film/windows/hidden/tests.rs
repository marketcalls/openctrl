use super::super::veil::Veil;
use super::*;
use openctrl_core::film::{Check, Guard, Kept};
use openctrl_core::screen::{Place, Running};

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

#[test]
fn an_address_that_does_not_come_stops_the_pictures_only_for_a_moment() {
    let (someone, nobody) = (rules(&["bank.example.com"]), rules(&[]));
    let soon = Some(("https://news.example.com/", Duration::from_millis(200)));
    let late = Some(("https://news.example.com/", Duration::from_secs(3)));
    let address = Ok("https://a.example.com/".to_string());
    assert_eq!(page(&someone, Some(address.clone()), soon), Ok(address));
    assert_eq!(page(&someone, None, soon), Err(Unreadable));
    assert_eq!(page(&someone, None, late), Ok(Err(Unreadable)));
    assert_eq!(page(&someone, None, None), Ok(Err(Unreadable)));
    let still = Ok(Ok("https://news.example.com/".to_string()));
    assert_eq!(page(&nobody, Some(Err(Unreadable)), soon), still);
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
            guard.add(now, Vec::new(), ms);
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
                    let kept = |it: Veiled| Kept {
                        number: it.number,
                        seen: it.seen.into_iter().map(place).collect(),
                    };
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
            let is_covered = |it: &Place| {
                it.x <= area.x
                    && it.y <= area.y
                    && it.x + it.width >= area.x + area.width
                    && it.y + it.height >= area.y + area.height
            };
            assert!(
                picture.cover.iter().any(is_covered),
                "picture of {} ms shows the window as at {shown} ms: {area:?} {:?}",
                picture.frame,
                picture.cover
            );
        }
    }
}
