//! Finds the words in a picture with the recognizer that is part of Windows. Nothing leaves the computer for it.

use super::pixels::Pixels;
use openctrl_core::screen::{Picture, Place, Trouble};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

/// A person waits for it.
const LIMIT: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    /// On the screen, in points. The same way of counting as in the picture's own place.
    pub place: Place,
}

/// The words of each line, from the top to the bottom. An error if this computer cannot read pictures: then nobody knows what
/// is in it, which is something else than no words at all.
pub fn lines(picture: &Picture) -> Result<Vec<Vec<Word>>, Trouble> {
    let (send, receive) = channel();
    let picture = picture.clone();
    thread::spawn(move || {
        // SAFETY: every success is paired with one `CoUninitialize` on the same thread.
        let ready = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let _ = send.send(recognize(&picture));
        if ready.is_ok() {
            // SAFETY: nothing of COM is left on this thread.
            unsafe { CoUninitialize() };
        }
    });
    receive.recv_timeout(LIMIT).map_err(|_| Trouble::NoAnswer)?
}

fn recognize(picture: &Picture) -> Result<Vec<Vec<Word>>, Trouble> {
    let broken = || Trouble::Failed("This picture could not be read.".into());
    let pixels = Pixels::from_png(&picture.png).ok_or_else(broken)?;
    let engine = engine().ok_or_else(|| {
        Trouble::Failed(
            "Windows has no text recognition for the languages of this computer.".into(),
        )
    })?;
    let most = OcrEngine::MaxImageDimension().map_or(2600, |it| it as usize);
    let pixels = clear(pixels, picture.place, most);
    let bitmap = bitmap(&pixels).map_err(|_| broken())?;
    read(&engine, &bitmap, &pixels, picture.place).map_err(|error| {
        Trouble::Failed(format!(
            "The text could not be recognized: {}",
            error.message()
        ))
    })
}

/// Large enough to read. On a display with normal density many letters are only six pixels high, and the recognizer of Windows
/// misses whole words then.
fn clear(pixels: Pixels, shows: Place, most: usize) -> Pixels {
    let is_coarse = (pixels.width as f32) < shows.width * 1.5;
    let fits = pixels.width.max(pixels.height) * 2 <= most;
    let larger = (is_coarse && fits).then(|| pixels.doubled()).flatten();
    larger.unwrap_or(pixels).at_most(most)
}

fn engine() -> Option<OcrEngine> {
    let own = OcrEngine::TryCreateFromUserProfileLanguages().ok();
    own.or_else(|| {
        // Better one that knows only some of the letters than none.
        let languages = OcrEngine::AvailableRecognizerLanguages().ok()?;
        OcrEngine::TryCreateFromLanguage(&languages.GetAt(0).ok()?).ok()
    })
}

fn bitmap(pixels: &Pixels) -> windows::core::Result<SoftwareBitmap> {
    let writer = DataWriter::new()?;
    writer.WriteBytes(&pixels.bytes)?;
    let (width, height) = (pixels.width as i32, pixels.height as i32);
    SoftwareBitmap::CreateCopyFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Bgra8,
        width,
        height,
    )
}

fn read(
    engine: &OcrEngine,
    bitmap: &SoftwareBitmap,
    pixels: &Pixels,
    shows: Place,
) -> Result<Vec<Vec<Word>>, windows::core::Error> {
    let found = engine.RecognizeAsync(bitmap)?.join()?;
    let mut lines = Vec::new();
    for line in found.Lines()? {
        let mut words = Vec::new();
        for word in line.Words()? {
            let at = word.BoundingRect()?;
            words.push(Word {
                text: word.Text()?.to_string(),
                place: pixels.place([at.X, at.Y, at.Width, at.Height], shows),
            });
        }
        lines.push(words);
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_coarse_picture_is_enlarged() {
        let picture = |width: usize| Pixels::new(width, 10, vec![0; width * 40]).unwrap();
        let shows = Place {
            width: 100.0,
            height: 10.0,
            ..Place::default()
        };
        for (width, most, after) in [
            (100, 2600, 200),
            (125, 2600, 250),
            (200, 2600, 200),
            (100, 150, 100),
            (300, 150, 150),
        ] {
            assert_eq!(clear(picture(width), shows, most).width, after, "{width}");
        }
    }

    #[test]
    fn a_broken_picture_is_an_error_and_no_empty_page() {
        let picture = Picture {
            png: b"no picture".as_slice().into(),
            place: Place::default(),
        };
        assert!(lines(&picture).is_err());
    }
}
