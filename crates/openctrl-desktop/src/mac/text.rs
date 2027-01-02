//! Finds the words in a picture with the recognizer that is part of macOS. Nothing leaves the computer for it.

use objc2::AnyThread;
use objc2::rc::{Retained, autoreleasepool};
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSArray, NSData, NSDictionary, NSRange};
use objc2_vision::{
    VNImageRequestHandler, VNRecognizeTextRequest, VNRecognizedTextObservation,
    VNRequestTextRecognitionLevel,
};
use openctrl_core::screen::{Picture, Place, Trouble, Word};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

/// A person waits for it. The first time takes longer, because the system gets its model ready.
const LIMIT: Duration = Duration::from_secs(5);

/// The words of each line. An error if this computer cannot read the picture: then nobody knows what is in it, which is
/// something else than no words at all.
pub fn lines(picture: &Picture) -> Result<Vec<Vec<Word>>, Trouble> {
    let (send, receive) = channel();
    let picture = picture.clone();
    thread::spawn(move || {
        let found = autoreleasepool(|_| recognize(&picture));
        let _ = send
            .send(found.ok_or_else(|| Trouble::Failed("This picture could not be read.".into())));
    });
    receive.recv_timeout(LIMIT).map_err(|_| Trouble::NoAnswer)?
}

fn recognize(picture: &Picture) -> Option<Vec<Vec<Word>>> {
    let request = VNRecognizeTextRequest::new();
    request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
    // It would make words out of codes.
    request.setUsesLanguageCorrection(false);
    request.setAutomaticallyDetectsLanguage(true);
    request.setMinimumTextHeight(0.0);
    let handler = VNImageRequestHandler::initWithData_options(
        VNImageRequestHandler::alloc(),
        &NSData::with_bytes(&picture.png),
        &NSDictionary::new(),
    );
    let requests = NSArray::from_retained_slice(&[Retained::into_super(Retained::into_super(
        request.clone(),
    ))]);
    handler.performRequests_error(&requests).ok()?;
    let lines = request.results()?;
    lines
        .iter()
        .map(|line| words(&line, picture.place))
        .collect()
}

/// Nothing if there is a line that it cannot say anything about.
fn words(line: &VNRecognizedTextObservation, shows: Place) -> Option<Vec<Word>> {
    let best = line.topCandidates(1).firstObject()?;
    let text = best.string().to_string();
    // SAFETY: only reads a number.
    let whole = unsafe { line.boundingBox() };
    let word = |word: &str| {
        // The system counts in halves of characters.
        let from = word.as_ptr() as usize - text.as_ptr() as usize;
        let from = text[..from].encode_utf16().count();
        let range = NSRange::new(from, word.encode_utf16().count());
        // SAFETY: the range lies in this text.
        let part = unsafe { best.boundingBoxForRange_error(range) };
        // SAFETY: only reads a number.
        let part = part.map_or(whole, |it| unsafe { it.boundingBox() });
        Word {
            text: word.into(),
            place: on_screen(part, shows),
        }
    };
    Some(text.split_whitespace().map(word).collect())
}

/// The system counts from the bottom, and from 0 to 1.
fn on_screen(part: CGRect, shows: Place) -> Place {
    let [x, y, width, height] = [
        part.origin.x,
        part.origin.y,
        part.size.width,
        part.size.height,
    ]
    .map(|it| it as f32);
    Place {
        x: shows.x + x * shows.width,
        y: shows.y + (1.0 - y - height) * shows.height,
        width: width * shows.width,
        height: height * shows.height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_app_kit::{
        NSBitmapImageFileType, NSBitmapImageRep, NSColor, NSFont, NSFontAttributeName,
        NSGraphicsContext, NSRectFill, NSStringDrawing,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use openctrl_core::privacy::Masker;
    use std::time::Instant;

    const WIDTH: f32 = 700.0;
    const HEIGHT: f32 = 440.0;

    /// A window at 100, 50 on the screen, with one pixel for each point. The texts with the place of their upper left corner.
    fn window(texts: &[(&str, f64, f64)], letters: f64) -> Picture {
        // SAFETY: the memory for the pixels comes from the system, and only this thread draws.
        let page = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(), std::ptr::null_mut(), WIDTH as isize, HEIGHT as isize, 8, 4, true, false,
                objc2_app_kit::NSDeviceRGBColorSpace, 0, 0,
            )
        }
        .unwrap();
        let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&page).unwrap();
        NSGraphicsContext::setCurrentContext(Some(&context));
        NSColor::whiteColor().set();
        let size = NSSize::new(f64::from(WIDTH), f64::from(HEIGHT));
        NSRectFill(NSRect::new(NSPoint::new(0.0, 0.0), size));
        let font = NSFont::systemFontOfSize(letters);
        // SAFETY: a font is what belongs to this name.
        unsafe {
            let how = NSDictionary::from_slices(&[NSFontAttributeName], &[font.as_ref()]);
            for (text, x, y) in texts {
                let text = NSString::from_str(text);
                let height = text.sizeWithAttributes(Some(&how)).height;
                let place = NSPoint::new(*x, size.height - y - height);
                text.drawAtPoint_withAttributes(place, Some(&how));
            }
        }
        NSGraphicsContext::setCurrentContext(None);
        // SAFETY: no settings are given.
        let png = unsafe {
            page.representationUsingType_properties(
                NSBitmapImageFileType::PNG,
                &NSDictionary::new(),
            )
        };
        Picture {
            png: png.unwrap().to_vec().into(),
            place: Place {
                x: 100.0,
                y: 50.0,
                width: WIDTH,
                height: HEIGHT,
            },
        }
    }

    /// As the task does it: whoever gets no answer asks again. For a program that the system has not seen yet, getting ready can
    /// take many seconds.
    fn read(picture: &Picture) -> Result<Vec<Vec<Word>>, Trouble> {
        let mut tries = (0..12).map(|_| lines(picture));
        let answer = tries.find(|it| *it != Err(Trouble::NoAnswer));
        answer.unwrap_or(Err(Trouble::NoAnswer))
    }

    fn all(picture: &Picture) -> Vec<Word> {
        read(picture).unwrap().into_iter().flatten().collect()
    }

    #[test]
    fn the_words_are_found_where_they_stand() {
        let picture = window(
            &[("Hello Sam", 40.0, 30.0), ("Total 482913", 300.0, 200.0)],
            14.0,
        );
        let words = all(&picture);
        let word = |text: &str| words.iter().find(|it| it.text == text).expect(text).place;
        let (hello, number) = (word("Hello"), word("482913"));
        assert!((138.0..146.0).contains(&hello.x), "{hello:?}");
        assert!((76.0..90.0).contains(&hello.y), "{hello:?}");
        assert!(hello.width < 45.0 && hello.height < 24.0, "{hello:?}");
        assert!(word("Sam").x > hello.x + hello.width - 4.0);
        assert!((430.0..446.0).contains(&number.x), "{number:?}");
        assert!((246.0..262.0).contains(&number.y), "{number:?}");
    }

    /// The small letters of a list, and nothing is made up for codes.
    #[test]
    fn small_letters_and_codes_are_read_as_they_are() {
        let code = "kT7pQz-4481-Xw";
        let picture = window(
            &[("Card 4111 1111 1111 1111", 20.0, 20.0), (code, 20.0, 60.0)],
            11.0,
        );
        let words: Vec<String> = all(&picture).into_iter().map(|word| word.text).collect();
        assert_eq!(words, ["Card", "4111", "1111", "1111", "1111", code]);
    }

    #[test]
    fn no_words_are_something_else_than_no_picture() {
        assert_eq!(read(&window(&[], 14.0)), Ok(vec![]));
        let broken = Picture {
            png: b"no picture".as_slice().into(),
            ..window(&[], 14.0)
        };
        assert!(matches!(read(&broken), Err(Trouble::Failed(_))));
    }

    /// The whole way: what is private cannot be read any more in what an AI gets, not even by the same recognizer.
    #[test]
    fn what_is_private_cannot_be_read_in_the_covered_picture() {
        let picture = window(
            &[
                ("Pay with 4111 1111 1111 1111 today", 20.0, 20.0),
                ("Password:", 20.0, 80.0),
                ("tulip77garden", 260.0, 80.0),
                ("Your code is 482913", 20.0, 140.0),
                ("Lunch with Sam", 20.0, 200.0),
            ],
            14.0,
        );
        let covered = Masker::new(None)
            .cover(&picture, &read(&picture).unwrap(), &[])
            .unwrap();
        let after = Picture {
            png: covered.file().into(),
            ..picture
        };
        let text: Vec<String> = all(&after).into_iter().map(|word| word.text).collect();
        let text = text.join(" ");
        assert!(
            !text.contains(|letter: char| letter.is_ascii_digit()),
            "{text}"
        );
        assert!(!text.contains("tulip"), "{text}");
        for word in ["Pay", "Password", "Lunch", "Sam"] {
            assert!(text.contains(word), "{word}: {text}");
        }
    }

    #[test]
    #[ignore = "only for trying"]
    #[expect(deprecated)]
    fn why_it_cannot_be_read() {
        let picture = window(
            &[("Hello Sam", 40.0, 30.0), ("Total 482913", 300.0, 200.0)],
            14.0,
        );
        use objc2::runtime::{AnyObject, NSObject};
        use objc2::{ClassType, msg_send};
        // SAFETY: only asks what this system has.
        let revisions: Retained<NSObject> =
            unsafe { msg_send![VNRecognizeTextRequest::class(), supportedRevisions] };
        println!("TRY revisions {revisions:?}");
        let has = |revision: usize| -> bool {
            // SAFETY: only asks whether a number is in it.
            unsafe { msg_send![&revisions, containsIndex: revision] }
        };
        let request = VNRecognizeTextRequest::new();
        // SAFETY: only asks, and nothing is written for an error.
        let devices: Option<Retained<NSObject>> = unsafe {
            msg_send![&request, supportedComputeStageDevicesAndReturnError: std::ptr::null_mut::<*mut AnyObject>()]
        };
        println!("TRY devices {devices:?}");
        for (level, name) in [
            (VNRequestTextRecognitionLevel::Accurate, "accurate"),
            (VNRequestTextRecognitionLevel::Fast, "fast"),
        ] {
            for cpu in [false, true] {
                for (automatic, revision) in
                    [(true, 0), (false, 0), (false, 1), (false, 2), (true, 3)]
                {
                    if revision > 0 && !has(revision) {
                        continue;
                    }
                    for again in 0..2 {
                        let begin = Instant::now();
                        let request = VNRecognizeTextRequest::new();
                        if revision > 0 {
                            // SAFETY: only sets a number that is one of the allowed ones.
                            unsafe { request.setRevision(revision) };
                        }
                        request.setRecognitionLevel(level);
                        request.setUsesLanguageCorrection(false);
                        request.setAutomaticallyDetectsLanguage(automatic);
                        request.setMinimumTextHeight(0.0);
                        // SAFETY: only sets a flag.
                        unsafe { request.setUsesCPUOnly(cpu) };
                        let handler = VNImageRequestHandler::initWithData_options(
                            VNImageRequestHandler::alloc(),
                            &NSData::with_bytes(&picture.png),
                            &NSDictionary::new(),
                        );
                        let requests = NSArray::from_retained_slice(&[Retained::into_super(
                            Retained::into_super(request.clone()),
                        )]);
                        let done = handler.performRequests_error(&requests);
                        let why = done.as_ref().err().map(|it| {
                            (
                                it.domain().to_string(),
                                it.code(),
                                it.localizedDescription().to_string(),
                                format!("{:?}", it.userInfo()),
                            )
                        });
                        let found: Option<Vec<String>> = request.results().map(|all| {
                            all.iter()
                                .filter_map(|it| {
                                    Some(it.topCandidates(1).firstObject()?.string().to_string())
                                })
                                .collect()
                        });
                        println!(
                            "TRY {name}, cpu {cpu}, automatic {automatic}, revision {revision}, try {again}: {why:?}, found {found:?}, {:?}",
                            begin.elapsed()
                        );
                    }
                }
            }
        }
    }

    /// For the numbers in the plan. Not a test of anything.
    #[test]
    #[ignore = "measures"]
    fn how_long_it_takes() {
        let line = "The quick brown fox jumps over the lazy dog and runs into the wood 2026";
        let texts: Vec<_> = (0..24)
            .map(|row| (line, 20.0, f64::from(row) * 18.0))
            .collect();
        let picture = window(&texts, 12.0);
        for _ in 0..5 {
            let begin = Instant::now();
            let words = lines(&picture).map(|it| it.iter().flatten().count());
            println!("{words:?} words in {:?}", begin.elapsed());
        }
    }
}
