//! The pictures of one window or one display, as Windows composes them. Windows calls this part of itself `Windows.Graphics.Capture`.
//!
//! <https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture>

use super::between::Bell;
use super::graphics::{Card, Memory};
use super::system::{of_system, stamp};
use crate::windows::points::Area;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use windows::Foundation::Metadata::ApiInformation;
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{
    Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::core::{HSTRING, Result, factory};

/// So many pictures Windows can have at work. One of them is held here until it is needed, and when all are taken, Windows leaves out
/// what comes next.
const BUFFERS: i32 = 4;

#[derive(Clone, Copy)]
pub enum Whose {
    Window(HWND),
    Display(HMONITOR),
}

/// Whether this Windows can do it without the pointer in the pictures, which is so since version 2004 of Windows 10. The pointer is
/// drawn later, when the video is saved.
pub fn is_there() -> bool {
    knows("IsCursorCaptureEnabled") && GraphicsCaptureSession::IsSupported().unwrap_or(false)
}

/// A newer Windows knows more about it than an older one.
fn knows(property: &str) -> bool {
    let class = HSTRING::from("Windows.Graphics.Capture.GraphicsCaptureSession");
    ApiInformation::IsPropertyPresent(&class, &HSTRING::from(property)).unwrap_or(false)
}

/// Runs until it is dropped. Belongs to one thread.
pub struct Capture {
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    item: GraphicsCaptureItem,
    /// What was asked of them has to be taken back at the end.
    told: (i64, i64),
    is_closed: Arc<AtomicBool>,
    /// The size that Windows makes its pictures in.
    size: SizeInt32,
    /// By the clock of the system.
    began: Duration,
    newest: Option<Direct3D11CaptureFrame>,
    memory: Option<Memory>,
    content: Option<Content>,
    /// Windows may have left out a picture, so the newest one need not show the last change.
    is_doubtful: bool,
}

/// What lies in the memory.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Content {
    /// Of the window or the display, in pixels. Less of it lies in the memory if only a part was wanted.
    pub width: u32,
    pub height: u32,
    pub part: (u32, u32),
    /// When Windows composed it, by the clock of the system.
    pub stamp: Duration,
}

impl Capture {
    /// `bell` rings whenever there is something new.
    pub fn open(whose: Whose, card: &Card, bell: &Arc<Bell>) -> Result<Capture> {
        let windows = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        // SAFETY: a window or a display that is gone by now only gives an error.
        let item: GraphicsCaptureItem = unsafe {
            match whose {
                Whose::Window(window) => windows.CreateForWindow(window)?,
                Whose::Display(display) => windows.CreateForMonitor(display)?,
            }
        };
        let size = at_least_one(item.Size()?);
        let form = DirectXPixelFormat::B8G8R8A8UIntNormalized;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &card.for_pictures,
            form,
            BUFFERS,
            size,
        )?;
        // Both come from threads of Windows, which must not wait for anything.
        let rings = bell.clone();
        let arrived = pool.FrameArrived(&TypedEventHandler::new(move |_, _| {
            rings.ring();
            Ok(())
        }))?;
        let (rings, is_closed) = (bell.clone(), Arc::new(AtomicBool::new(false)));
        let closes = is_closed.clone();
        let closed = item.Closed(&TypedEventHandler::new(move |_, _| {
            closes.store(true, Ordering::Relaxed);
            rings.ring();
            Ok(())
        }))?;
        let session = pool.CreateCaptureSession(&item)?;
        let capture = Capture {
            pool,
            session,
            item,
            told: (arrived, closed),
            is_closed,
            size,
            began: stamp(),
            newest: None,
            memory: None,
            content: None,
            is_doubtful: false,
        };
        capture.session.SetIsCursorCaptureEnabled(false)?;
        // A yellow frame around what is recorded, which is not in the pictures. Windows lets it go only for a program that the person
        // allowed it, and asking for that would be a question. Without it, the system accepts the wish and does nothing:
        // https://learn.microsoft.com/en-us/uwp/api/windows.graphics.capture.graphicscapturesession.isborderrequired
        if knows("IsBorderRequired") {
            let _ = capture.session.SetIsBorderRequired(false);
        }
        capture.session.StartCapture()?;
        Ok(capture)
    }

    /// From Windows 11 24H2 on, the menus and dialogs of a window can be in its pictures. Then it says true, and whatever else of this
    /// kind lies over the window is in them, too.
    pub fn show_menus(&self) -> bool {
        knows("IncludeSecondaryWindows") && self.session.SetIncludeSecondaryWindows(true).is_ok()
    }

    /// The window was closed, or the display is gone.
    pub fn is_closed(&self) -> bool {
        self.is_closed.load(Ordering::Relaxed)
    }

    /// Takes what has arrived and keeps the newest of it. Says whether there was something.
    pub fn arrived(&mut self) -> bool {
        let mut count = 0;
        // An error means that there is none.
        while let Ok(frame) = self.pool.TryGetNextFrame() {
            count += 1;
            if let Some(older) = self.newest.replace(frame) {
                let _ = older.Close(); // so Windows can use its place again
            }
        }
        if count > 0 {
            // All places were taken. What came after that is lost.
            self.is_doubtful = count >= BUFFERS - 1;
        }
        count > 0
    }

    /// Brings the newest picture into memory if there is one. `part` is what is wanted of it, and without one it is everything.
    pub fn bring(&mut self, card: &Card, part: Option<Area>) -> Result<()> {
        let Some(frame) = self.newest.take() else {
            return Ok(());
        };
        let content = at_least_one(frame.ContentSize()?);
        // A window that became larger is cut off in this one. Beyond a smaller one lies something from before.
        let valid = Area {
            left: 0,
            top: 0,
            right: content.Width.min(self.size.Width),
            bottom: content.Height.min(self.size.Height),
        };
        let part = part.map_or(Some(valid), |it| it.overlap(valid));
        let part = part.unwrap_or_default();
        let side = |it: i32| u32::try_from(it).unwrap_or(0);
        let wanted = (side(part.width()), side(part.height()));
        let fits = |it: &Memory| it.width >= wanted.0 && it.height >= wanted.1;
        if !self.memory.as_ref().is_some_and(fits) {
            self.memory = Some(card.memory(wanted.0, wanted.1)?);
        }
        if let Some(memory) = self.memory.as_ref().filter(|_| !part.is_empty()) {
            let surface = frame.Surface()?;
            let real = surface.Description()?;
            if (real.Width, real.Height) != (self.size.Width, self.size.Height)
                || content != self.size
            {
                println!(
                    "ASK content {content:?}, pool {:?}, surface {}x{}, part {part:?}, memory {}x{}",
                    self.size, real.Width, real.Height, memory.width, memory.height
                );
            }
            card.copy(&surface, part, memory)?;
            if let Some(why) = card.removed() {
                println!("ASK REMOVED after the copy: {why:?}");
            }
        }
        self.content = Some(Content {
            width: side(content.Width),
            height: side(content.Height),
            part: wanted,
            // The first one can be from long ago if nothing has changed since, and the screen still looked like this when it began.
            stamp: of_system(frame.SystemRelativeTime()?.Duration).max(self.began),
        });
        let _ = frame.Close(); // nobody needs it any more
        if content != self.size {
            self.size = content;
            let form = DirectXPixelFormat::B8G8R8A8UIntNormalized;
            // All pictures of the old size go, so the last change may be among them.
            let result = self
                .pool
                .Recreate(&card.for_pictures, form, BUFFERS, content);
            println!("ASK new size {result:?}, {:?}", card.removed());
            result?;
            self.is_doubtful = true;
        }
        Ok(())
    }

    /// Nothing before the first picture.
    pub fn in_memory(&self) -> Option<(&Memory, Content)> {
        self.memory.as_ref().zip(self.content)
    }

    /// Something has arrived that is not in memory yet.
    pub fn has_newer(&self) -> bool {
        self.newest.is_some()
    }

    /// Whether what is in memory is from after this moment, and nothing can have been left out since.
    pub fn is_sure(&self, moment: Duration) -> bool {
        !self.is_doubtful && self.content.is_some_and(|it| it.stamp > moment)
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        // Nothing of this can go wrong in a way that matters: all of it ends here.
        let _ = self.pool.RemoveFrameArrived(self.told.0);
        let _ = self.item.RemoveClosed(self.told.1);
        if let Some(frame) = self.newest.take() {
            let _ = frame.Close();
        }
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

/// Windows makes no pictures without pixels.
fn at_least_one(size: SizeInt32) -> SizeInt32 {
    SizeInt32 {
        Width: size.Width.max(1),
        Height: size.Height.max(1),
    }
}
