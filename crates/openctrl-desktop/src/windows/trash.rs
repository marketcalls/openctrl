//! The recycle bin. Windows deletes for good what does not fit into it, or what lies on a disk without one. Here it asks for each file
//! first whether it can go there, and leaves it where it is if not.

use super::apps::with_com;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::thread;
use windows::Win32::Foundation::{E_ABORT, E_ACCESSDENIED, ERROR_SHARING_VIOLATION};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::{
    COPYENGINE_E_ACCESS_DENIED_SRC, COPYENGINE_E_REQUIRES_ELEVATION,
    COPYENGINE_E_SHARING_VIOLATION_SRC, FOF_ALLOWUNDO, FOF_NO_CONNECTED_ELEMENTS,
    FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOFX_EARLYFAILURE, FOFX_RECYCLEONDELETE,
    FileOperation, IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl,
    IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH, TSF_DELETE_RECYCLE_IF_POSSIBLE,
};
use windows::core::{HRESULT, HSTRING, PCWSTR, Ref, Result as Done, implement};

/// Gives back where the file is then.
pub fn put(file: &Path) -> Result<Option<PathBuf>, String> {
    let file = HSTRING::from(file);
    // It needs a thread of its own kind, and nobody knows of which kind this one is.
    let work = thread::spawn(move || with_com(|| recycle(&file)));
    work.join().unwrap_or_else(|_| Err(FAILED.into()))
}

/// What Windows said about the file on the way.
enum News {
    WouldBeGone,
    Is(Option<PathBuf>),
    Failed(HRESULT),
}

fn recycle(file: &HSTRING) -> Result<Option<PathBuf>, String> {
    let (send, news) = channel();
    // SAFETY: COM is ready on this thread, and all of this stays on it.
    let done = unsafe { operate(file, send) };
    match news.try_iter().last() {
        Some(News::Is(now)) => Ok(now),
        Some(News::WouldBeGone) => Err(
            "The recycle bin does not take this file, so I left it where it is. It is too large for it, or the disk has none."
                .into(),
        ),
        Some(News::Failed(why)) => Err(in_words(why)),
        None => Err(done.err().map_or(FAILED.into(), |why| in_words(why.code()))),
    }
}

/// # Safety
/// COM has to be ready on this thread, for a single one.
unsafe fn operate(file: &HSTRING, send: Sender<News>) -> Done<()> {
    let sink: IFileOperationProgressSink = Sink(send).into();
    // SAFETY: as the function says. Everything that is passed lives until the end.
    unsafe {
        let operation: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        operation.SetOperationFlags(
            FOFX_RECYCLEONDELETE
                | FOF_ALLOWUNDO
                | FOF_NOCONFIRMATION
                | FOF_NOERRORUI
                | FOF_SILENT
                | FOF_NO_CONNECTED_ELEMENTS
                | FOFX_EARLYFAILURE,
        )?;
        let item: IShellItem = SHCreateItemFromParsingName(file, None)?;
        operation.DeleteItem(&item, &sink)?;
        operation.PerformOperations()
    }
}

const FAILED: &str = "Windows did not put the file into the recycle bin. It is still where it was.";

fn in_words(why: HRESULT) -> String {
    match why {
        COPYENGINE_E_SHARING_VIOLATION_SRC => OPEN.into(),
        why if why == ERROR_SHARING_VIOLATION.to_hresult() => OPEN.into(),
        COPYENGINE_E_ACCESS_DENIED_SRC | COPYENGINE_E_REQUIRES_ELEVATION | E_ACCESSDENIED => {
            "I may not delete anything in this folder, so the file is still there.".into()
        }
        _ => FAILED.into(),
    }
}

const OPEN: &str =
    "Another app has the file open, so it is still there.\nClose it there, and say it again.";

#[implement(IFileOperationProgressSink)]
struct Sink(Sender<News>);

impl Sink_Impl {
    fn tell(&self, news: News) {
        // Whoever asked waits until the end, so this always arrives.
        let _ = self.0.send(news);
    }
}

impl IFileOperationProgressSink_Impl for Sink_Impl {
    /// The only moment at which one can still say no.
    fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> Done<()> {
        let goes_to_the_bin = TSF_DELETE_RECYCLE_IF_POSSIBLE.0.cast_unsigned();
        if flags & goes_to_the_bin != 0 {
            return Ok(());
        }
        self.tell(News::WouldBeGone);
        Err(E_ABORT.into())
    }

    fn PostDeleteItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        done: HRESULT,
        now: Ref<IShellItem>,
    ) -> Done<()> {
        if done == E_ABORT {
            return Ok(());
        }
        self.tell(match done.is_ok() {
            true => News::Is(now.as_ref().and_then(path)),
            false => News::Failed(done),
        });
        Ok(())
    }

    fn StartOperations(&self) -> Done<()> {
        Ok(())
    }

    fn FinishOperations(&self, _: HRESULT) -> Done<()> {
        Ok(())
    }

    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Done<()> {
        Ok(())
    }

    fn PostRenameItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Done<()> {
        Ok(())
    }

    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Done<()> {
        Ok(())
    }

    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Done<()> {
        Ok(())
    }

    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Done<()> {
        Ok(())
    }

    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Done<()> {
        Ok(())
    }

    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Done<()> {
        Ok(())
    }

    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Done<()> {
        Ok(())
    }

    fn UpdateProgress(&self, _: u32, _: u32) -> Done<()> {
        Ok(())
    }

    fn ResetTimer(&self) -> Done<()> {
        Ok(())
    }

    fn PauseTimer(&self) -> Done<()> {
        Ok(())
    }

    fn ResumeTimer(&self) -> Done<()> {
        Ok(())
    }
}

fn path(item: &IShellItem) -> Option<PathBuf> {
    // SAFETY: Windows makes the text, and it is given back once.
    unsafe {
        let name = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = name.to_hstring().to_os_string();
        CoTaskMemFree(Some(name.0.cast()));
        Some(path.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_trouble_is_told_in_words() {
        for code in [
            E_ACCESSDENIED,
            ERROR_SHARING_VIOLATION.to_hresult(),
            E_ABORT,
        ] {
            let text = in_words(code);
            assert!(text.contains("still"), "{text}");
        }
    }

    #[test]
    #[ignore = "puts a file into the recycle bin"]
    fn a_file_goes_to_the_bin_and_comes_back() {
        let name = format!("openctrl-test-{}.txt", std::process::id());
        let file = std::env::temp_dir().join(name);
        std::fs::write(&file, "nothing").unwrap();
        let beside = file.with_extension("beside");
        std::fs::create_dir(&beside).unwrap();
        let trashed = crate::keep::to_trash(&file, &beside).unwrap();
        assert!(!file.exists());
        assert_eq!(trashed.back().unwrap().file, file);
        assert_eq!(std::fs::read(&file).unwrap(), b"nothing");
        std::fs::remove_file(&file).unwrap();
        std::fs::remove_dir_all(&beside).unwrap();
    }
}
