//! Only asks the computer, and proves nothing.

#![allow(clippy::all, clippy::undocumented_unsafe_blocks)]

use super::*;
use crate::video::line::Encoder;
use crate::video::tests::{Folder, SIZE, format, number, numbered, strength, time_of, tone};
use crate::video::windows::encode::ask::WISHES;
use crate::video::windows::encode::File;
use crate::video::{Pace, RATE};
use std::time::Instant;
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFSourceReaderEx, IMFTransform, MFT_FRIENDLY_NAME_Attribute,
};

fn all_of(it: &IMFAttributes) -> Vec<String> {
    unsafe {
        (0..it.GetCount().unwrap())
            .map(|index| {
                let (mut key, mut value) = (GUID::zeroed(), PROPVARIANT::default());
                it.GetItemByIndex(index, &mut key, Some(&mut value)).unwrap();
                let blob = it.GetBlobSize(&key).ok().map(|length| {
                    let mut all = vec![0; length as usize];
                    it.GetBlob(&key, &mut all, None).unwrap();
                    let words: String = all
                        .iter()
                        .map(|it| match it.is_ascii_graphic() {
                            true => char::from(*it).to_string(),
                            false => format!(" {it:02x}"),
                        })
                        .collect();
                    format!("{length} bytes: {words}")
                });
                let pair = it.GetUINT64(&key).ok().map(|it| (it >> 32, it as u32));
                format!("{key:?} = {} {pair:?} {blob:?}", value)
            })
            .collect()
    }
}

fn source_of(run: &Run) -> IMFMediaSource {
    let mut place = std::ptr::null_mut();
    unsafe {
        let all = MF_SOURCE_READER_MEDIASOURCE.0 as u32;
        let wanted = GUID::zeroed();
        run.reader.GetServiceForStream(all, &wanted, &IMFMediaSource::IID, &mut place).unwrap();
        IMFMediaSource::from_raw(place)
    }
}

#[test]
#[ignore = "only asks"]
fn which_track_is_which() {
    let folder = Folder::new();
    for (index, sounds) in [&[1, 2][..], &[2, 1], &[1, 1], &[2, 2], &[1], &[2]].into_iter().enumerate() {
        for is_finished in [true, false] {
            let file = folder.file(&format!("{index} {is_finished}.mp4"));
            let mut out = File::create(&file, &format(SIZE, sounds, Pace::Patient)).unwrap();
            for picture in 0..90 {
                out.picture(&numbered(picture, SIZE)).unwrap();
                let start = u64::from(picture) * 1_600;
                for (track, channels) in sounds.iter().enumerate() {
                    let hertz = [440.0, 1_000.0][track];
                    let (from, length) = (time_of(picture), time_of(1));
                    let sound = tone(hertz, *channels, from, length);
                    out.sound(track, start, &sound.samples).unwrap();
                }
            }
            if is_finished {
                out.finish(time_of(90)).unwrap();
            }
            drop(out);
            println!("== channels {sounds:?}, finished {is_finished}");
            let run = Run::open(&file).unwrap();
            let about = unsafe { source_of(&run).CreatePresentationDescriptor().unwrap() };
            println!("the file: {:#?}", all_of(&about.cast().unwrap()));
            for (stream, kind) in run.streams() {
                let (mut is_on, mut one) = (Default::default(), None);
                unsafe { about.GetStreamDescriptorByIndex(stream, &mut is_on, &mut one) }.unwrap();
                let one = one.unwrap();
                let id = unsafe { one.GetStreamIdentifier() };
                println!("-- stream {stream}: identifier {id:?}, chosen {is_on:?}");
                if is_finished || index == 0 {
                    println!("descriptor {:#?}", all_of(&one.cast().unwrap()));
                    println!("kind {:#?}", all_of(&kind.cast().unwrap()));
                }
                let mut own = Run::open(&file).unwrap();
                own.choose(stream).unwrap();
                let Ok((kind, has_point)) = own.plain_sound(stream) else {
                    println!("no sound");
                    continue;
                };
                println!("{kind:?}");
                let (mut all, mut times) = (Vec::new(), Vec::new());
                while let Ok(Some(piece)) = own.next() {
                    times.push(piece.time);
                    all.extend(read(&piece.content, |it| samples::from_bytes(it, has_point)).unwrap());
                }
                let middle = &all[all.len() / 4..all.len() / 4 * 3];
                let [low, high] = [440.0, 1_000.0].map(|it| strength(middle, kind.channels as u16, it));
                let seconds = all.len() as f64 / kind.channels as f64 / f64::from(RATE);
                println!("440 Hz: {low:.3}, 1000 Hz: {high:.3}, {seconds:.4} s, {:?}", &times[..3]);
            }
        }
    }
}

fn memory() -> String {
    let mut all = Default::default();
    let mut counters = windows::Win32::System::SystemInformation::MEMORYSTATUSEX {
        dwLength: size_of::<windows::Win32::System::SystemInformation::MEMORYSTATUSEX>() as u32,
        ..all
    };
    unsafe { windows::Win32::System::SystemInformation::GlobalMemoryStatusEx(&mut counters) }.unwrap();
    all = counters;
    format!("{} MB free of {} MB", all.ullAvailPhys >> 20, all.ullTotalPhys >> 20)
}

fn what_comes(file: &Path, size: (u32, u32), from: Option<Duration>) {
    let mut run = Run::open(file).unwrap();
    let streams = run.streams();
    let (stream, kind) = streams.first().unwrap();
    if from.is_none() {
        println!("kind {:#?}", all_of(&kind.cast().unwrap()));
    }
    run.choose(*stream).unwrap();
    let wanted = run.media.kind(MFMediaType_Video, MFVideoFormat_NV12).unwrap();
    println!("decoder: {:?}", unsafe { run.reader.SetCurrentMediaType(*stream, None, &wanted) });
    if let Ok(more) = run.reader.cast::<IMFSourceReaderEx>() {
        for index in 0..5 {
            let (mut kind, mut it): (GUID, Option<IMFTransform>) = Default::default();
            let found = unsafe { more.GetTransformForStream(*stream, index, Some(&mut kind), &mut it) };
            let Some(it) = it.filter(|_| found.is_ok()) else { break };
            let about = unsafe { it.GetAttributes() };
            let name = about.as_ref().ok().map(all_of);
            println!("transform {index}: {kind:?} {name:?} {:?}", MFT_FRIENDLY_NAME_Attribute);
        }
    }
    if let Some(from) = from {
        run.go_to(from);
    }
    for round in 0..100 {
        let (mut flags, mut time, mut content) = (0, 0, None);
        let began = Instant::now();
        let result = unsafe {
            run.reader.ReadSample(*stream, 0, None, Some(&mut flags), Some(&mut time), Some(&mut content))
        };
        let took = began.elapsed();
        let seen = content.as_ref().map(|content: &IMFSample| {
            let kind = unsafe { run.reader.GetCurrentMediaType(*stream) }.unwrap();
            if round == 0 || flags != 0 {
                println!("decoded kind {:#?}", all_of(&kind.cast().unwrap()));
            }
            let shape = Rc::new(Shape::of(&kind, |_| Colors::USUAL).unwrap());
            let length = unsafe { content.GetTotalLength() };
            let (_, _, width, height) = shape.seen;
            let frame = Frame { content: content.clone(), shape };
            let picture = frame.picture(Duration::ZERO, (width as u32, height as u32));
            (width, height, length, picture.map(|it| number(&it, size)))
        });
        println!("{round}: {result:?} flags {flags:#x} time {time} {seen:?} took {took:?}");
        if result.is_err() || flags & 2 != 0 || (from.is_some() && round > 2) {
            break;
        }
    }
}

#[test]
#[ignore = "only asks"]
fn what_comes_of_a_large_video() {
    let folder = Folder::new();
    println!("{}", memory());
    for (size, count, ahead) in [
        ((1_920, 1_080), 5, Some(0)),
        ((2_560, 1_440), 5, Some(0)),
        ((3_840, 2_160), 3, None),
        ((3_840, 2_160), 3, Some(0)),
        ((3_840, 2_160), 12, None),
        ((3_840, 2_160), 12, Some(0)),
        ((3_840, 2_160), 60, Some(0)),
        ((1_296, 2_304), 12, Some(0)),
        ((4_096, 2_304), 12, Some(0)),
        ((2_160, 3_840), 12, Some(0)),
    ] {
        println!("== {size:?} {count} pictures, ahead {ahead:?}, {}", memory());
        WISHES.set((ahead, 100));
        let file = folder.file(&format!("{}x{} {count} {ahead:?}.mp4", size.0, size.1));
        let began = Instant::now();
        let written = File::of_size(size, &file, &format(size, &[], Pace::Patient)).and_then(|mut out| {
            for index in 0..count {
                out.picture(&numbered(index, size))?;
            }
            out.finish(time_of(count))
        });
        println!("written {written:?} in {:?}, {:?} bytes", began.elapsed(), file.metadata().map(|it| it.len()));
        WISHES.set((Some(0), 100));
        if written.is_ok() {
            what_comes(&file, size, None);
        }
    }
}

#[test]
#[ignore = "only asks"]
fn where_it_goes_on_after_a_jump() {
    let folder = Folder::new();
    let file = folder.file("jumps.mp4");
    let mut out = File::create(&file, &format(SIZE, &[], Pace::Patient)).unwrap();
    for index in 0..120 {
        out.picture(&numbered(index, SIZE)).unwrap();
    }
    out.finish(time_of(120)).unwrap();
    drop(out);
    what_comes(&file, SIZE, None);
    for index in [0, 1, 59, 60, 61, 119] {
        println!("== to {index}");
        what_comes(&file, SIZE, Some(time_of(index)));
    }
}

#[test]
#[ignore = "only asks"]
fn is_it_readable_while_somebody_has_it_open() {
    let folder = Folder::new();
    let file = folder.file("open.mp4");
    let mut out = File::create(&file, &format(SIZE, &[1], Pace::Patient)).unwrap();
    for index in 0..30 {
        out.picture(&numbered(index, SIZE)).unwrap();
    }
    out.finish(time_of(30)).unwrap();
    println!("the writer has it: {:?}", Run::open(&file).err());
    println!("the writer has it: {:?}", Source::open(&file).err());
    drop(out);
    println!("nobody has it: {:?}", Run::open(&file).err());
    println!("nobody has it: {:?}", Source::open(&file).err());
}
