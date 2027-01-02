//! Only asks the computer, and proves nothing.

#![allow(clippy::all, clippy::undocumented_unsafe_blocks)]

use super::*;
use crate::video::tests::{numbered, time_of};
use std::cell::Cell;
use windows::Win32::Media::MediaFoundation::{
    CODECAPI_AVLowLatencyMode, MFSampleExtension_CleanPoint, MFSampleExtension_DecodeTimestamp,
    MFSampleExtension_VideoEncodePictureType, eAVEncH264VProfile_Base, eAVEncH264VProfile_Main,
};

thread_local! {
    /// How many pictures it may look ahead, and the profile.
    pub static WISHES: Cell<(Option<u32>, i32)> = const { Cell::new((Some(0), 100)) };
}

fn kinds(data: &[u8]) -> Vec<String> {
    let mut all = Vec::new();
    let mut at = 0;
    while let Some(next) = data[at..].windows(3).position(|it| it == [0, 0, 1]) {
        at += next + 3;
        let Some(unit) = data.get(at..).filter(|it| it.len() > 2) else {
            break;
        };
        let bits: Vec<u8> = (unit[1..].iter().take(8))
            .flat_map(|byte| (0..8).rev().map(move |bit| byte >> bit & 1))
            .collect();
        let mut place = 0;
        let mut number = || {
            let mut zeros = 0;
            while bits.get(place) == Some(&0) {
                zeros += 1;
                place += 1;
            }
            let all = bits.get(place..place + zeros + 1).unwrap_or(&[]);
            place += zeros + 1;
            all.iter().fold(0_u32, |sum, bit| sum << 1 | u32::from(*bit)).saturating_sub(1)
        };
        let kind = unit[0] & 31;
        all.push(match kind {
            1 | 5 => format!("{kind}/ref{}/first{}/slice{}", unit[0] >> 5, number(), number()),
            _ => format!("{kind}"),
        });
    }
    all
}

fn out_of(encoder: &Transform) -> Vec<String> {
    let mut all = Vec::new();
    loop {
        let room = encoder.room.as_ref().map(|(sample, room)| {
            let _ = unsafe { room.SetCurrentLength(0) };
            sample.clone()
        });
        let mut output = [MFT_OUTPUT_DATA_BUFFER {
            pSample: ManuallyDrop::new(room),
            ..Default::default()
        }];
        let mut status = 0;
        let (result, sample) = unsafe {
            let result = encoder.it.ProcessOutput(0, &mut output, &mut status);
            let [output] = &mut output;
            drop(ManuallyDrop::take(&mut output.pEvents));
            (result, ManuallyDrop::take(&mut output.pSample))
        };
        if let Err(error) = result {
            if error.code() != MF_E_TRANSFORM_NEED_MORE_INPUT {
                all.push(format!("error {error:?}"));
            }
            return all;
        }
        let sample = sample.unwrap();
        unsafe {
            all.push(format!(
                "time {:?} decoded {:?} type {:?} key {:?} length {:?} {:?}",
                sample.GetSampleTime().unwrap(),
                sample.GetUINT64(&MFSampleExtension_DecodeTimestamp).map(|it| it as i64).ok(),
                sample.GetUINT32(&MFSampleExtension_VideoEncodePictureType).ok(),
                sample.GetUINT32(&MFSampleExtension_CleanPoint).ok(),
                sample.GetSampleDuration().ok(),
                read(&sample, kinds).unwrap(),
            ));
        }
    }
}

#[test]
#[ignore = "only asks"]
fn in_which_order_pictures_come() {
    let media = Media::start().unwrap();
    let (high, main, base) = (
        eAVEncH264VProfile_High.0,
        eAVEncH264VProfile_Main.0,
        eAVEncH264VProfile_Base.0,
    );
    for (ahead, profile, quick) in [
        (None, high, None),
        (Some(0), high, None),
        (Some(1), high, None),
        (Some(2), high, None),
        (None, high, Some(true)),
        (None, main, None),
        (Some(0), main, None),
        (None, base, None),
        (Some(2), base, None),
    ] {
        println!("== ahead {ahead:?}, profile {profile}, quick {quick:?}");
        let encoder = create(&CMSH264EncoderMFT).unwrap();
        let settings = encoder.cast::<ICodecAPI>();
        println!("settings: {:?}", settings.as_ref().err());
        let settings = settings.unwrap();
        let key = &CODECAPI_AVEncMPVDefaultBPictureCount;
        unsafe {
            println!(
                "supported {:?}, changeable {:?}, usual {:?}, now {:?}",
                settings.IsSupported(key),
                settings.IsModifiable(key),
                settings.GetDefaultValue(key).map(|it| format!("{it:?}")),
                settings.GetValue(key).map(|it| format!("{it:?}")),
            );
            if let Some(count) = ahead {
                println!("set: {:?}", settings.SetValue(key, &VARIANT::from(count)));
            }
            if let Some(quick) = quick {
                let it = settings.SetValue(&CODECAPI_AVLowLatencyMode, &VARIANT::from(quick));
                println!("quick: {it:?}");
            }
        }
        let size = (320, 240);
        WISHES.set((ahead, profile));
        let encoder = match quick {
            None => picture_encoder(&media, size, 30).unwrap().0,
            Some(_) => {
                let (_, sides) = (0, size);
                let kind = |minor: GUID| {
                    let kind = media.kind(MFMediaType_Video, minor).unwrap();
                    put_two(&kind, &MF_MT_FRAME_SIZE, sides.0, sides.1).unwrap();
                    put_two(&kind, &MF_MT_FRAME_RATE, 30, 1).unwrap();
                    put(&kind, &MF_MT_INTERLACE_MODE, 2).unwrap();
                    kind
                };
                let output = kind(MFVideoFormat_H264);
                put(&output, &MF_MT_AVG_BITRATE, 1_000_000).unwrap();
                put(&output, &MF_MT_MPEG2_PROFILE, profile as u32).unwrap();
                Transform::start(&media, encoder, &kind(MFVideoFormat_NV12), &output).unwrap()
            }
        };
        unsafe {
            println!("after: {:?}", settings.GetValue(key).map(|it| format!("{it:?}")));
        }
        for (index, millis) in [0, 83, 149, 232, 316, 406, 502, 589, 674, 754].into_iter().enumerate() {
            let picture = numbered(index as u32, size);
            let content = colors::from_bgra(&picture.pixels, size.0 as usize);
            let content = media.buffer(&content).unwrap();
            let time = Duration::from_millis(millis);
            let sample = media.sample(&content, time, Duration::from_millis(33)).unwrap();
            unsafe { encoder.it.ProcessInput(0, &sample, 0) }.unwrap();
            println!("in {millis}: {:#?}", out_of(&encoder));
        }
        for message in [MFT_MESSAGE_NOTIFY_END_OF_STREAM, MFT_MESSAGE_COMMAND_DRAIN] {
            unsafe { encoder.it.ProcessMessage(message, 0) }.unwrap();
        }
        println!("end: {:#?}", out_of(&encoder));
        WISHES.set((Some(0), high));
    }
    let _ = time_of(0);
}
