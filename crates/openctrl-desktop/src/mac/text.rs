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

const NOT_RECOGNIZED: &str = "The text could not be recognized";

/// The words of each line. An error if this computer cannot read the picture: then nobody knows what is in it, which is
/// something else than no words at all.
pub fn lines(picture: &Picture) -> Result<Vec<Vec<Word>>, Trouble> {
    let (send, receive) = channel();
    let picture = picture.clone();
    thread::spawn(move || {
        let _ = send.send(autoreleasepool(|_| recognize(&picture)));
    });
    receive.recv_timeout(LIMIT).map_err(|_| Trouble::NoAnswer)?
}

fn recognize(picture: &Picture) -> Result<Vec<Vec<Word>>, Trouble> {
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
    handler.performRequests_error(&requests).map_err(|error| {
        let why = error.localizedDescription();
        Trouble::Failed(format!("{NOT_RECOGNIZED}: {why}"))
    })?;
    let lines = request.results();
    let lines = lines.and_then(|lines| {
        let lines = lines.iter().map(|line| words(&line, picture.place));
        lines.collect()
    });
    lines.ok_or_else(|| Trouble::Failed("This picture could not be read.".into()))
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
    use std::process::Command;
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

    /// Nothing on a virtual computer whose recognizer does not work at all. On those of the checks with macOS 27.0.1 it cannot get its
    /// model ready, also not for the services of macOS itself. With macOS 15 and 26 it works there, and on a real Mac it has to work.
    fn lines_here(picture: &Picture) -> Option<Vec<Vec<Word>>> {
        match read(picture) {
            Err(Trouble::Failed(why)) if why.starts_with(NOT_RECOGNIZED) && is_virtual() => {
                println!("not tried, because this virtual computer reads no picture. {why}");
                None
            }
            found => Some(found.unwrap()),
        }
    }

    fn is_virtual() -> bool {
        let asked = Command::new("/usr/sbin/sysctl")
            .args(["-n", "kern.hv_vmm_present"])
            .output();
        asked.is_ok_and(|it| it.stdout.starts_with(b"1"))
    }

    fn all(picture: &Picture) -> Option<Vec<Word>> {
        Some(lines_here(picture)?.into_iter().flatten().collect())
    }

    #[test]
    fn the_words_are_found_where_they_stand() {
        let picture = window(
            &[("Hello Sam", 40.0, 30.0), ("Total 482913", 300.0, 200.0)],
            14.0,
        );
        let Some(words) = all(&picture) else {
            return;
        };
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
        let Some(words) = all(&picture) else {
            return;
        };
        let words: Vec<String> = words.into_iter().map(|word| word.text).collect();
        assert_eq!(words, ["Card", "4111", "1111", "1111", "1111", code]);
    }

    #[test]
    fn no_words_are_something_else_than_no_picture() {
        let none = lines_here(&window(&[], 14.0));
        assert!(none.is_none_or(|lines| lines.is_empty()));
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
        let Some(lines) = lines_here(&picture) else {
            return;
        };
        let covered = Masker::new(None).cover(&picture, &lines, &[]).unwrap();
        let after = Picture {
            png: covered.file().into(),
            ..picture
        };
        let words = all(&after).expect("it could read the picture before");
        let text: Vec<String> = words.into_iter().map(|word| word.text).collect();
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
