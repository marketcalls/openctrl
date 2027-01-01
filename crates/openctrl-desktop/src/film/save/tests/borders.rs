//! Where something begins or ends to be hidden, and where a cut is, the files have to agree with the picture that the person saw when
//! they said "here". One frame too many would show what they wanted to hide.

use super::*;

/// It shows what nobody may see. The one after it does not.
const SECRET: u32 = 30;
/// As large as the numbers.
const NUMBERS: Area = Area {
    x: 0.0,
    y: 0.0,
    width: 160.0,
    height: 64.0,
};

fn wait_for_picture(preview: &mut Preview) -> Picture {
    let since = Instant::now();
    loop {
        if let Some(picture) = preview.picture().filter(|_| !preview.is_rough()) {
            return picture;
        }
        assert!(since.elapsed() < LIMIT, "{:?}", preview.trouble());
        thread::sleep(Duration::from_millis(3));
    }
}

/// Everything that somebody gets to see of these changes, and the name of the file.
fn in_files(
    recording: &Recording,
    changes: &Changes,
    folder: &Folder,
) -> [(&'static str, Vec<Picture>); 2] {
    let save = |format| {
        let job = Job {
            format,
            ..job(recording, changes, folder)
        };
        saved(job).file
    };
    let gif = play(&save(Format::Gif)).into_iter().map(|it| it.1);
    [
        ("MP4", pictures(&save(Format::Mp4))),
        ("GIF", gif.collect()),
    ]
}

/// A silent video of some seconds, and the window in which it is cut.
fn opened(sample: Sample, folder: &Folder) -> Option<(Recording, Preview)> {
    let recording = sample.record(folder)?;
    let preview = Preview::open_silently(&recording, &cut(&recording, &[])).unwrap();
    Some((recording, preview))
}

fn silent(seconds: u32) -> Sample {
    Sample {
        seconds,
        tracks: Tracks::default(),
        ..Sample::default()
    }
}

/// They go on from picture to picture until the first one without the secret is there.
#[test]
fn up_to_here_ends_with_the_picture_that_one_sees() {
    let folder = Folder::new();
    let Some((recording, mut preview)) = opened(silent(2), &folder) else {
        return;
    };
    preview.go_to(Millis(1_005));
    assert_eq!(number(&wait_for_picture(&mut preview), SIZE), SECRET);
    preview.step_on();
    assert_eq!(number(&wait_for_picture(&mut preview), SIZE), SECRET + 1);
    let here = preview.time();

    let mut faults = Vec::new();
    let one = picture_at(&recording, &cut(&recording, &[]), here).unwrap();
    if number(&one, SIZE) != SECRET + 1 {
        faults.push("this moment as a picture".to_string());
    }
    let mut hidden = cut(&recording, &[]);
    hidden.hide(NUMBERS, Part::between(Millis(990), here));
    let mut trimmed = cut(&recording, &[]);
    trimmed.start = here;
    let cut_out = cut(&recording, &[(500, here.0)]);
    for (what, changes, first) in [
        ("hidden", hidden, 0),
        ("the start cut off", trimmed, SECRET + 1),
        ("cut out", cut_out, 0),
    ] {
        faults.extend(secrets(&recording, &changes, &folder, what, first));
    }
    assert!(faults.is_empty(), "at {here:?}: {faults:#?}");
}

/// In which files one sees the secret, or another number first.
fn secrets(
    recording: &Recording,
    changes: &Changes,
    folder: &Folder,
    what: &str,
    first: u32,
) -> Vec<String> {
    let mut faults = Vec::new();
    for (file, all) in in_files(recording, changes, folder) {
        let shown: Vec<u32> = all.iter().map(|it| number(it, SIZE)).collect();
        assert!(shown.last() > Some(&50), "{what}, {file}: {shown:?}");
        if shown[0] != first || shown.contains(&SECRET) {
            faults.push(format!("{what}, {file}: {shown:?}"));
        }
    }
    faults
}

/// They go back from picture to picture until the first one with the secret is there.
#[test]
fn from_here_on_begins_with_the_picture_that_one_sees() {
    let folder = Folder::new();
    let Some((recording, mut preview)) = opened(silent(2), &folder) else {
        return;
    };
    preview.go_to(Millis(1_040));
    assert_eq!(number(&wait_for_picture(&mut preview), SIZE), SECRET + 1);
    preview.step_back();
    assert_eq!(number(&wait_for_picture(&mut preview), SIZE), SECRET);
    let here = preview.time();

    let mut faults = Vec::new();
    let one = picture_at(&recording, &cut(&recording, &[]), here).unwrap();
    if number(&one, SIZE) != SECRET {
        faults.push("this moment as a picture".to_string());
    }
    let mut hidden = cut(&recording, &[]);
    hidden.hide(NUMBERS, Part::between(here, Millis(1_034)));
    let cut_out = cut(&recording, &[(here.0, 1_034)]);
    for (what, changes) in [("hidden", hidden), ("cut out", cut_out)] {
        faults.extend(secrets(&recording, &changes, &folder, what, 0));
    }
    assert!(faults.is_empty(), "at {here:?}: {faults:#?}");
}

/// Nobody can say a thousandth of a second. So a border often lies a little beside the picture that the person means, and what is seen
/// for so short a time is noticed by nobody who looks at the video before they give it away.
#[test]
fn what_is_seen_too_shortly_to_be_noticed_is_not_in_the_file() {
    let folder = Folder::new();
    let Some((recording, mut preview)) = opened(silent(2), &folder) else {
        return;
    };
    // The secret is seen from 1,000 to 1,033 or 1,034.
    let mut faults = Vec::new();
    for (from, to) in [(990, 1_031), (1_002, 1_040), (1_002, 1_031)] {
        let mut hidden = cut(&recording, &[]);
        hidden.hide(NUMBERS, Part::between(Millis(from), Millis(to)));
        let cut_out = cut(&recording, &[(from, to)]);
        for (what, changes) in [("hidden", hidden), ("cut out", cut_out)] {
            let what = format!("{what} from {from} to {to}");
            faults.extend(secrets(&recording, &changes, &folder, &what, 0));
            // And in the window, which stands still at both borders.
            preview.change(&changes);
            for at in [from, to] {
                let shown = number(&in_window(&mut preview, Millis(at)), SIZE);
                if shown == SECRET && !(from..to).contains(&at) {
                    faults.push(format!("{what}, in the window at {at}"));
                }
            }
        }
    }
    let mut trimmed = cut(&recording, &[]);
    trimmed.start = Millis(1_031);
    let what = "the start cut off";
    faults.extend(secrets(&recording, &trimmed, &folder, what, SECRET + 1));
    let mut ends = cut(&recording, &[]);
    (ends.start, ends.end) = (Millis(0), Some(Millis(1_002)));
    for (file, all) in in_files(&recording, &ends, &folder) {
        let last = all.last().map(|it| number(it, SIZE));
        if last == Some(SECRET) {
            faults.push(format!("the end cut off, {file}: {last:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
