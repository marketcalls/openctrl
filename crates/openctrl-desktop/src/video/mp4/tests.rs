//! How a file is built, on every system. On a Mac the system also reads what was written.

use super::*;
use crate::video::kinds::kinds;
use crate::video::tests::Folder;
use std::fs;
use std::io::Cursor;

const SETS: [u8; 17] = [
    0, 0, 0, 1, 0x67, 100, 0, 40, 0xac, 0, 0, 0, 1, 0x68, 0xee, 0x3c, 0x80,
];

fn unit(is_key: bool, size: usize) -> Vec<u8> {
    let mut data = if is_key { SETS.to_vec() } else { Vec::new() };
    data.extend([0, 0, 0, 1, if is_key { 0x65 } else { 0x41 }]);
    data.extend(vec![7; size]);
    data
}

fn millis(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// The names and lengths of what stands at the top of a file, or in an atom.
fn top(mut data: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut all = Vec::new();
    while data.len() >= 8 {
        let length = u32::from_be_bytes(data[..4].try_into().unwrap()) as u64;
        let name = String::from_utf8(data[4..8].to_vec()).unwrap();
        let (length, header) = match length {
            1 => (u64::from_be_bytes(data[8..16].try_into().unwrap()), 16),
            length => (length, 8),
        };
        all.push((name, data[header..length as usize].to_vec()));
        data = &data[length as usize..];
    }
    assert!(data.is_empty(), "{} bytes too many", data.len());
    all
}

fn names(data: &[u8]) -> Vec<String> {
    top(data).into_iter().map(|it| it.0).collect()
}

/// Goes down into atoms with these names.
fn find(data: &[u8], path: &[&str]) -> Vec<u8> {
    path.iter().fold(data.to_vec(), |data, name| {
        let found = top(&data).into_iter().find(|it| it.0 == *name);
        found.unwrap_or_else(|| panic!("no {name}")).1
    })
}

fn numbers(data: &[u8]) -> Vec<u32> {
    let all = data.as_chunks::<4>().0.iter();
    all.map(|it| u32::from_be_bytes(*it)).collect()
}

fn written(out: &Mp4<Cursor<Vec<u8>>>) -> Vec<u8> {
    out.out.get_ref().clone()
}

#[test]
fn it_grows_in_pieces_and_ends_as_a_usual_file() {
    let mut out = Mp4::new(Cursor::new(Vec::new()), (320, 240), &[1, 2], 0);
    for index in 0..75_u64 {
        let time = Duration::from_secs(1) * index as u32 / 30;
        out.add_picture(time, &unit(index % 60 == 0, 100 + index as usize))
            .unwrap();
        out.add_sound(0, vec![1; 9]);
        out.add_sound(1, vec![2; 8]);
    }
    // As it is after a crash
    let until_now = written(&out);
    assert_eq!(
        names(&until_now),
        ["ftyp", "free", "moov", "moof", "mdat", "moof", "mdat"]
    );
    out.finish(millis(2_600)).unwrap();
    let all = written(&out);
    assert_eq!(names(&all), ["ftyp", "mdat", "moov"]);
    let list = find(&all, &["moov"]);
    assert_eq!(names(&list), ["mvhd", "trak", "trak", "trak"]);
    let table = find(&list, &["trak", "mdia", "minf", "stbl"]);
    let keys = numbers(&find(&table, &["stss"]));
    assert_eq!(keys, [0, 2, 1, 61]);
    let sizes = numbers(&find(&table, &["stsz"]));
    assert_eq!(sizes[2], 75);
    // Every picture is where the list says: after the first key come the others, piece by piece.
    let runs = find(&table, &["co64"]);
    let place = |run: usize| {
        let bytes = runs[8 + run * 8..][..8].try_into().unwrap();
        u64::from_be_bytes(bytes) as usize
    };
    for (run, first) in [(0, 0), (1, 30), (2, 60)] {
        let size = u32::from_be_bytes(all[place(run)..][..4].try_into().unwrap());
        assert_eq!(size, 101 + first as u32, "run {run}");
        assert_eq!(sizes[3 + first], size + 4);
    }
    // The last one is seen until the end.
    let lengths = numbers(&find(&table, &["stts"]));
    assert_eq!(lengths, [0, 2, 74, 3_000, 1, 12_000]);
}

/// Windows would read nothing of an unfinished file from a head on that lies in two of its blocks.
#[test]
fn the_head_of_a_piece_never_lies_in_two_blocks() {
    let write = |first: usize| {
        let mut out = Mp4::new(Cursor::new(Vec::new()), (64, 64), &[2], 0);
        for second in 0..4 {
            let size = if second == 0 { first } else { 50 };
            out.add_picture(millis(second * 1_000), &unit(true, size))
                .unwrap();
            (0..9).for_each(|_| out.add_sound(0, vec![1; 9]));
        }
        out
    };
    let places = |data: &[u8]| {
        let mut place = 0;
        let all = top(data).into_iter().map(|(name, content)| {
            place += content.len() + 8;
            (name, place - content.len() - 8, content.len() + 8)
        });
        all.collect::<Vec<_>>()
    };
    let begins = places(&written(&write(0)))[5].1;
    let block = BLOCK as usize;
    for left in (0..40).chain((40..480).step_by(20)) {
        let first = block - left - begins;
        let mut out = write(first);
        let until_now = written(&out);
        let all = places(&until_now);
        let heads = all.iter().enumerate().map(|(index, (name, place, size))| {
            let head = match name.as_str() {
                "moof" => size + 8,
                _ => 8,
            };
            assert!(name != "moof" || all[index + 1].0 == "mdat");
            (name, *place, head)
        });
        for (name, place, head) in heads {
            let last = place + head - 1;
            assert_eq!(
                place / block,
                last / block,
                "{left} left: {name} at {place}"
            );
        }
        assert_eq!(all.iter().filter(|it| it.0 == "moof").count(), 3, "{left}");
        // The pictures are still where the file says, before the end and after it.
        let sizes = [first + 1, 51, 51, 51].map(|it| it as u32);
        let is_there = |data: &[u8], place: usize, index: usize| {
            assert_eq!(numbers(&data[place..][..4]), [sizes[index]], "{left}");
        };
        let moofs = all.iter().filter(|it| it.0 == "moof");
        for (index, (_, place, size)) in moofs.enumerate() {
            let run = find(&until_now[*place..][..*size], &["moof", "traf", "trun"]);
            is_there(&until_now, place + numbers(&run)[2] as usize, index);
        }
        out.finish(millis(4_000)).unwrap();
        let all = written(&out);
        let runs = find(&all, &["moov", "trak", "mdia", "minf", "stbl", "co64"]);
        for (index, run) in runs[8..].as_chunks::<8>().0.iter().enumerate() {
            is_there(&all, u64::from_be_bytes(*run) as usize, index);
        }
    }
}

/// The encoder fills its last packet up with silence. If that was counted, the video would be longer than its pictures.
#[test]
fn the_sound_ends_with_the_pictures() {
    let mut out = Mp4::new(Cursor::new(Vec::new()), (64, 64), &[1, 2], 0);
    for index in 0..30_u64 {
        let time = millis(index * 1_000) / 30;
        out.add_picture(time, &unit(index == 0, 9)).unwrap();
    }
    // 48,128 samples in one track, and the other one ended before.
    (0..47).for_each(|_| out.add_sound(0, vec![1; 9]));
    (0..9).for_each(|_| out.add_sound(1, vec![1; 9]));
    out.finish(millis(1_000)).unwrap();
    let list = find(&written(&out), &["moov"]);
    assert_eq!(numbers(&find(&list, &["mvhd"]))[3..5], [1_000, 1_000]);
    let tracks = top(&list).into_iter().filter(|it| it.0 == "trak");
    let sounds: Vec<Vec<u32>> = tracks
        .skip(1)
        .map(|(_, track)| {
            let media = find(&track, &["mdia"]);
            let length = numbers(&find(&media, &["mdhd"]))[7];
            let lengths = numbers(&find(&media, &["minf", "stbl", "stts"]));
            [&[length], &lengths[1..]].concat()
        })
        .collect();
    assert_eq!(sounds[0], [48_000, 2, 46, 1_024, 1, 896]);
    assert_eq!(sounds[1], [9_216, 1, 9, 1_024]);
}

/// Windows lists them in another order, so each has to be known by what it says about itself. Also after a crash.
#[test]
fn no_two_tracks_say_the_same_about_themselves() {
    let folder = Folder::new();
    let file = folder.file("same.mp4");
    for sounds in [[1, 1], [2, 2]] {
        let mut out = Mp4::new(Cursor::new(Vec::new()), (64, 64), &sounds, 0);
        for second in 0..3 {
            out.add_picture(millis(second * 1_000), &unit(true, 9))
                .unwrap();
            out.add_sound(0, vec![1; 9]);
            out.add_sound(1, vec![2; 9]);
        }
        let after_a_crash = written(&out);
        out.finish(millis(3_000)).unwrap();
        let mut all = Vec::new();
        for bytes in [after_a_crash, written(&out)] {
            fs::write(&file, bytes).unwrap();
            all.push(kinds(&file).unwrap());
        }
        assert_eq!(all[0], all[1]);
        let [picture, one, other] = &all[0][..] else {
            panic!("{} tracks", all[0].len());
        };
        assert!(one != other && one != picture);
    }
}

#[test]
fn times_that_make_no_sense_do_not_break_the_file() {
    let mut out = Mp4::new(Cursor::new(Vec::new()), (64, 64), &[], 0);
    // Nobody can read a picture before the first key.
    out.add_picture(millis(0), &unit(false, 9)).unwrap();
    out.add_picture(millis(0), &[]).unwrap();
    assert!(written(&out).is_empty());
    for time in [500, 500, 700, 9_000, 9_000] {
        out.add_picture(millis(time), &unit(true, 9)).unwrap();
    }
    out.finish(Duration::ZERO).unwrap();
    let all = written(&out);
    let table = find(&all, &["moov", "trak", "mdia", "minf", "stbl"]);
    let lengths = numbers(&find(&table, &["stts"]));
    // The first one is seen from the beginning.
    assert_eq!(lengths[2..4], [1, 45_000]);
    let pairs = lengths[2..].as_chunks::<2>().0.iter();
    let length: u32 = pairs.map(|it| it[0] * it[1]).sum();
    assert_eq!(length, 810_002);
}

/// An encoder can keep a picture back until it has a later one. What it says about the times is then wrong here, and a video with
/// wrong times would hide something at the wrong moment. Nobody would notice, so it ends.
#[test]
fn a_picture_that_comes_after_a_later_one_is_an_error() {
    let mut out = Mp4::new(Cursor::new(Vec::new()), (64, 64), &[], 0);
    for time in [0, 67] {
        out.add_picture(millis(time), &unit(time == 0, 9)).unwrap();
    }
    let result = out.add_picture(millis(33), &unit(false, 9));
    assert!(matches!(result, Err(Trouble::Broken(_))), "{result:?}");
}

#[test]
fn nothing_at_all_is_said() {
    let mut out = Mp4::new(Cursor::new(Vec::new()), (64, 64), &[1], 0);
    out.add_sound(0, vec![1; 5]);
    out.add_sound(7, vec![1; 5]);
    assert_eq!(out.finish(millis(900)), Err(Trouble::Empty));
    assert!(written(&out).is_empty());
}

/// A file that nobody can read must not look like a finished one.
#[test]
fn an_encoder_that_says_nothing_about_its_pictures_is_refused() {
    let mut out = Mp4::new(Cursor::new(Vec::new()), (64, 64), &[], 0);
    let without_sets = unit(true, 9)[SETS.len()..].to_vec();
    out.add_picture(millis(0), &without_sets).unwrap();
    assert!(matches!(out.finish(millis(900)), Err(Trouble::Broken(_))));
    assert!(written(&out).is_empty());
    // It may also say it before.
    let mut out = Mp4::new(Cursor::new(Vec::new()), (64, 64), &[], 0);
    out.set(Sets::of(&SETS));
    out.add_picture(millis(0), &without_sets).unwrap();
    assert_eq!(out.finish(millis(900)), Ok(()));
}

/// Some encoders only know it for sure when the first picture is done.
#[test]
fn what_a_picture_says_about_itself_counts_more() {
    let before = [0, 0, 1, 0x67, 77, 0, 31, 1, 0, 0, 1, 0x68, 9];
    let mut out = Mp4::new(Cursor::new(Vec::new()), (64, 64), &[], 0);
    out.set(Sets::of(&before));
    out.add_picture(millis(0), &unit(true, 9)).unwrap();
    assert_eq!(out.sets, Sets::of(&SETS));
    out.finish(millis(900)).unwrap();
}

#[test]
fn a_full_disk_is_noticed() {
    assert_eq!(failed(io::ErrorKind::StorageFull.into()), Trouble::NoSpace);
    assert_eq!(failed(io::ErrorKind::AlreadyExists.into()), Trouble::Exists);
}

/// The system of a Mac made the pictures and the sound, and it reads what was made of them here.
#[cfg(target_os = "macos")]
mod on_a_mac {
    use super::*;
    use crate::video::tests::{
        SIZE, format, number, numbered, strength, time_of, tone, write, writer,
    };
    use crate::video::{Pace, Reader, Trouble, list_first, system::Source};
    use std::path::Path;

    /// Of the encoder of a Mac.
    const BEFORE_SOUND: u32 = 2_112;

    /// Four seconds with both tracks, written again by the code for Windows.
    fn again(folder: &Folder, file: &Path, is_finished: bool) {
        let made = folder.file("made.mp4");
        write(&made, Pace::Patient, 4).unwrap();
        copy(&made, file, &[1, 2], BEFORE_SOUND, is_finished);
    }

    fn copy(made: &Path, file: &Path, sounds: &[u16], before_sound: u32, is_finished: bool) {
        let (source, about) = Source::open(made).unwrap();
        let packets = source.packets();
        let out = fs::File::create(file).unwrap();
        let mut out = Mp4::new(out, SIZE, sounds, before_sound);
        let mut sounds: Vec<_> = packets.sounds.into_iter().map(Vec::into_iter).collect();
        for (time, data) in packets.pictures {
            for (track, packets) in sounds.iter_mut().enumerate() {
                for packet in packets.by_ref().take(2) {
                    out.add_sound(track, packet);
                }
            }
            out.add_picture(time, &data).unwrap();
        }
        if is_finished {
            out.finish(about.length).unwrap();
        }
    }

    fn numbers_of(reader: &Reader) -> Vec<u32> {
        let pictures = reader.pictures_from(Duration::ZERO, None).unwrap();
        let pictures = pictures.map(|it| {
            let picture = it.unwrap();
            let number = number(&picture, SIZE);
            assert!(picture.time.abs_diff(time_of(number)) < millis(1));
            number
        });
        pictures.collect()
    }

    #[test]
    fn the_system_reads_what_was_written_here() {
        let folder = Folder::new();
        let file = folder.file("again.mp4");
        again(&folder, &file, true);
        can_be_read(&file);
        list_first(&file, |_| Ok::<_, Trouble>(())).unwrap();
        assert_eq!(names(&fs::read(&file).unwrap()), ["ftyp", "moov", "mdat"]);
        can_be_read(&file);
    }

    fn can_be_read(file: &Path) {
        let reader = Reader::open(file).unwrap();
        let about = reader.about();
        assert_eq!((about.width, about.height), SIZE);
        assert!(
            about.length.abs_diff(Duration::from_secs(4)) < millis(60),
            "{about:?}"
        );
        assert!((about.rate - 30.0).abs() < 0.5, "{about:?}");
        assert_eq!(about.sounds, [1, 2]);
        assert_eq!(numbers_of(&reader), (0..120).collect::<Vec<u32>>());
        for index in [3, 77, 119] {
            let picture = reader.picture_at(time_of(index) + millis(2)).unwrap();
            assert_eq!(number(&picture, SIZE), index);
        }
        for (track, hertz) in [(0, 440.0), (1, 1_000.0)] {
            let pieces = reader.sound_from(track, Duration::ZERO).unwrap();
            let all: Vec<f32> = pieces.flat_map(|it| it.unwrap().samples).collect();
            let channels = about.sounds[track];
            let seconds = all.len() as f64 / f64::from(channels) / f64::from(crate::video::RATE);
            assert!((seconds - 4.0).abs() < 0.1, "{seconds} s");
            let middle = &all[all.len() / 4..all.len() / 4 * 3];
            assert!(strength(middle, channels, hertz) > 0.4);
        }
    }

    /// Also if the encoder says that nothing comes before the sound, as the one of Windows does.
    #[test]
    fn sound_is_heard_at_its_time() {
        let folder = Folder::new();
        let (made, file) = (folder.file("made.mp4"), folder.file("again.mp4"));
        let writer = writer(&made, &format(SIZE, &[1], Pace::Patient)).unwrap();
        for index in 0..60 {
            writer.picture(numbered(index, SIZE)).unwrap();
        }
        let second = Duration::from_secs(1);
        writer.sound(0, &tone(1_000.0, 1, second, second)).unwrap();
        writer.finish(Duration::ZERO).unwrap();
        let extra = f64::from(BEFORE_SOUND) / f64::from(crate::video::RATE);
        for (is_finished, before_sound, wanted) in [
            (true, BEFORE_SOUND, 1.0),
            (false, BEFORE_SOUND, 1.0),
            (true, 0, 1.0 + extra),
        ] {
            copy(&made, &file, &[1], before_sound, is_finished);
            let reader = Reader::open(&file).unwrap();
            let pieces = reader.sound_from(0, Duration::ZERO).unwrap();
            let loud = pieces.map(Result::unwrap).find_map(|piece| {
                let loud = piece.samples.iter().position(|it| it.abs() > 0.2)?;
                Some(piece.time.as_secs_f64() + loud as f64 / f64::from(crate::video::RATE))
            });
            let Some(heard) = loud else {
                assert!(!is_finished, "no sound");
                continue;
            };
            assert!(
                (heard - wanted).abs() < 0.01,
                "at {heard} s instead of {wanted} s, finished: {is_finished}"
            );
        }
    }

    /// Wherever it was cut off: the last second may be gone, and nothing else.
    #[test]
    fn what_was_left_after_a_crash_can_be_read() {
        let folder = Folder::new();
        let file = folder.file("crash.mp4");
        again(&folder, &file, false);
        let all = fs::read(&file).unwrap();
        for lost in [0, 1, 5_000] {
            fs::write(&file, &all[..all.len() - lost]).unwrap();
            let reader = Reader::open(&file).unwrap();
            let seen = numbers_of(&reader);
            println!(
                "{lost} bytes lost: {} pictures, {:?}",
                seen.len(),
                reader.about()
            );
            assert!(seen.len() >= if lost == 0 { 90 } else { 60 });
            assert_eq!(seen, (0..seen.len() as u32).collect::<Vec<u32>>());
            assert!(reader.about().length >= Duration::from_secs(2));
        }
    }
}
