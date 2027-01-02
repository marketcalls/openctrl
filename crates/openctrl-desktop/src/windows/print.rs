//! Prints on the printer that the person uses otherwise. It opens no window and asks nothing. The verb "print" of Windows would open
//! one for pictures, and somebody would have to click.

use super::bitmap::Bitmap;
use crate::keep::{Laid, Paper, lay, unless_stopped};
use openctrl_core::screen::{Signal, Trouble};
use std::ffi::c_void;
use std::mem::size_of;
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;
use windows::Win32::Graphics::Gdi::{
    BITMAPINFO, BITMAPINFOHEADER, CreateDCW, DIB_RGB_COLORS, DeleteDC, GET_DEVICE_CAPS_INDEX,
    GetDeviceCaps, HALFTONE, HDC, HORZRES, LOGPIXELSX, LOGPIXELSY, SRCCOPY, SetBrushOrgEx,
    SetStretchBltMode, StretchDIBits, VERTRES,
};
use windows::Win32::Graphics::Printing::{
    ClosePrinter, GetDefaultPrinterW, GetPrinterW, OpenPrinterW, PRINTER_HANDLE, PRINTER_INFO_2W,
};
use windows::Win32::Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

/// A printer in a network that is off can keep Windows waiting for long.
const LIMIT: Duration = Duration::from_secs(60);

pub fn print(png: &[u8], title: &str, signal: &Signal) -> Result<(), Trouble> {
    let picture = Bitmap::read(png).ok_or_else(failed)?;
    unless_stopped(signal)?;
    let (title, signal) = (HSTRING::from(title), signal.clone());
    let (send, done) = channel();
    thread::spawn(move || {
        // Whoever asked may have given up waiting.
        let _ = send.send(print_on_default(&picture, &title, &signal));
    });
    // Nobody knows then whether the printer has it already.
    done.recv_timeout(LIMIT).unwrap_or(Err(Trouble::Unclear))
}

fn print_on_default(picture: &Bitmap, title: &HSTRING, signal: &Signal) -> Result<(), Trouble> {
    let name = default_printer().ok_or_else(no_printer)?;
    if port(&name).is_some_and(|port| writes_a_file(&port)) {
        return Err(Trouble::Failed(
            "No real printer is set up: the one that Windows uses only writes files.\nSay “save it as a PDF”, or choose a printer in the \
             settings of Windows."
                .into(),
        ));
    }
    let printer = Printer::open(&name).ok_or_else(failed)?;
    let size = picture.size();
    let laid = lay(size, printer.paper()).ok_or_else(failed)?;
    let turned = laid.turned.then(|| picture.turned());
    let picture = turned.as_ref().unwrap_or(picture);
    let flat = picture.flat().ok_or_else(failed)?;
    unless_stopped(signal)?;
    printer.print(picture.size(), &flat, laid, title, signal)
}

fn failed() -> Trouble {
    Trouble::Failed(
        "The picture was not printed.\nSay “print it” to try again, or “save it”.".into(),
    )
}

fn no_printer() -> Trouble {
    Trouble::Failed(
        "This computer has no printer yet.\nAdd one in the settings of Windows under “Printers & scanners”, and say “print it” again."
            .into(),
    )
}

/// They ask for the name of a file first, or send a fax, and nobody has asked for that.
fn writes_a_file(port: &str) -> bool {
    let port = port.trim().to_lowercase();
    ["portprompt:", "file:", "shrfax:", "nul:", "xpsport:"].contains(&port.as_str())
}

fn default_printer() -> Option<HSTRING> {
    let mut length = 0;
    // SAFETY: the first call only asks how much room it needs, and the second one gets that much.
    unsafe {
        let _ = GetDefaultPrinterW(None, &mut length);
        let mut name = vec![0_u16; length as usize];
        if name.is_empty() {
            return None;
        }
        let is_there = GetDefaultPrinterW(Some(PWSTR(name.as_mut_ptr())), &mut length);
        let end = name.iter().position(|it| *it == 0)?;
        is_there.as_bool().then(|| HSTRING::from_wide(&name[..end]))
    }
}

/// Where the printer gets its work from, such as a cable, a network or a question for the name of a file.
fn port(name: &HSTRING) -> Option<String> {
    let mut printer = PRINTER_HANDLE::default();
    // SAFETY: the handle is closed again below.
    unsafe { OpenPrinterW(name, &mut printer, None) }.ok()?;
    let mut needed = 0;
    // SAFETY: only asks how much room it needs.
    let _ = unsafe { GetPrinterW(printer, 2, None, &mut needed) };
    // Numbers of eight bytes, so that it lies as Windows expects it.
    let mut room = vec![0_u64; (needed as usize).div_ceil(size_of::<u64>())];
    // SAFETY: the same memory, seen as bytes.
    let bytes =
        unsafe { std::slice::from_raw_parts_mut(room.as_mut_ptr().cast(), needed as usize) };
    // SAFETY: it is as large as Windows asked for.
    let is_there = unsafe { GetPrinterW(printer, 2, Some(bytes), &mut needed) }.is_ok();
    // SAFETY: opened above.
    let _ = unsafe { ClosePrinter(printer) };
    if !is_there || room.len() * size_of::<u64>() < size_of::<PRINTER_INFO_2W>() {
        return None;
    }
    // SAFETY: Windows has filled it, and its texts lie in the same memory.
    unsafe {
        let about = &*room.as_ptr().cast::<PRINTER_INFO_2W>();
        about.pPortName.to_string().ok()
    }
}

/// A drawing that goes to a printer.
struct Printer(HDC);

impl Printer {
    fn open(name: &HSTRING) -> Option<Printer> {
        // SAFETY: closed again when this ends.
        let printer = unsafe { CreateDCW(w!("WINSPOOL"), name, PCWSTR::null(), None) };
        (!printer.is_invalid()).then_some(Printer(printer))
    }

    fn paper(&self) -> Paper {
        let ask = |what: GET_DEVICE_CAPS_INDEX| {
            // SAFETY: only reads a number.
            let number = unsafe { GetDeviceCaps(Some(self.0), what) };
            u32::try_from(number).unwrap_or(0)
        };
        Paper {
            width: ask(HORZRES),
            height: ask(VERTRES),
            dots: (ask(LOGPIXELSX), ask(LOGPIXELSY)),
        }
    }

    fn print(
        &self,
        size: (u32, u32),
        flat: &[u8],
        laid: Laid,
        title: &HSTRING,
        signal: &Signal,
    ) -> Result<(), Trouble> {
        let about = DOCINFOW {
            cbSize: size_of::<DOCINFOW>() as i32,
            lpszDocName: PCWSTR(title.as_ptr()),
            ..DOCINFOW::default()
        };
        // SAFETY: the title lives until the end.
        if unsafe { StartDocW(self.0, &about) } <= 0 {
            return Err(failed());
        }
        let drawn = self
            .draw(size, flat, laid)
            .and_then(|()| unless_stopped(signal));
        // SAFETY: begun above, and ended once.
        unsafe {
            if let Err(why) = drawn {
                // The printer has nothing yet.
                AbortDoc(self.0);
                return Err(why);
            }
            // From here on it goes to the printer.
            (EndDoc(self.0) > 0).then_some(()).ok_or(Trouble::Unclear)
        }
    }

    fn draw(&self, size: (u32, u32), flat: &[u8], laid: Laid) -> Result<(), Trouble> {
        let signed = |it: u32| i32::try_from(it).map_err(|_| failed());
        let (width, height) = (signed(size.0)?, signed(size.1)?);
        let pixels = flat.get(Bitmap::length_of_header()..).ok_or_else(failed)?;
        let about = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: height,
                biPlanes: 1,
                biBitCount: 24,
                biSizeImage: u32::try_from(pixels.len()).map_err(|_| failed())?,
                ..BITMAPINFOHEADER::default()
            },
            ..BITMAPINFO::default()
        };
        // SAFETY: the pixels are as many as the header says, because both come from the same picture.
        let lines = unsafe {
            if StartPage(self.0) <= 0 {
                return Err(failed());
            }
            SetStretchBltMode(self.0, HALFTONE);
            let _ = SetBrushOrgEx(self.0, 0, 0, None);
            let lines = StretchDIBits(
                self.0,
                signed(laid.left)?,
                signed(laid.top)?,
                signed(laid.width)?,
                signed(laid.height)?,
                0,
                0,
                width,
                height,
                Some(pixels.as_ptr().cast::<c_void>()),
                &about,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            if EndPage(self.0) <= 0 { 0 } else { lines }
        };
        (lines > 0).then_some(()).ok_or_else(failed)
    }
}

impl Drop for Printer {
    fn drop(&mut self) {
        // SAFETY: made by this, and used by nobody else.
        let _ = unsafe { DeleteDC(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_only_writes_files_is_no_printer() {
        for port in ["PORTPROMPT:", "FILE:", "SHRFAX:", "nul:"] {
            assert!(writes_a_file(port), "{port}");
        }
        for port in ["USB001", "IP_192.0.2.7", "WSD-1234", "LPT1:", ""] {
            assert!(!writes_a_file(port), "{port}");
        }
    }

    /// Only asks. Nothing is ever printed in a test.
    #[test]
    fn a_computer_says_whether_it_has_a_printer() {
        match default_printer() {
            Some(name) => println!("It has one. Its port is known: {}", port(&name).is_some()),
            None => println!("It has none."),
        }
    }
}
