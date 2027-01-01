//! The trash of a Mac. Each disk has its own.

use objc2_foundation::{NSFeatureUnsupportedError, NSFileWriteNoPermissionError};
use objc2_foundation::{
    NSFileManager, NSFileNoSuchFileError, NSFileWriteVolumeReadOnlyError, NSURL,
};
use std::path::{Path, PathBuf};

/// Gives back where the file is then.
pub fn put(file: &Path) -> Result<Option<PathBuf>, String> {
    let url = NSURL::from_file_path(file).ok_or(FAILED)?;
    let mut now = None;
    let done =
        NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&url, Some(&mut now));
    done.map_err(|why| in_words(why.code()))?;
    Ok(now.and_then(|it| it.to_file_path()))
}

const FAILED: &str = "macOS did not put the file into the trash. It is still where it was.";

#[allow(non_upper_case_globals)] // names of the system
fn in_words(code: isize) -> String {
    match code {
        NSFeatureUnsupportedError => {
            "There is no trash on this disk, so I left the file where it is.".into()
        }
        NSFileWriteNoPermissionError | NSFileWriteVolumeReadOnlyError => {
            "I may not delete anything in this folder, so the file is still there.\nAllow openctrl to use the folder in the privacy \
             settings of the system, and say it again."
                .into()
        }
        NSFileNoSuchFileError => "The file is not there any more.".into(),
        _ => FAILED.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_trouble_is_told_in_words() {
        for code in [
            NSFeatureUnsupportedError,
            NSFileWriteNoPermissionError,
            NSFileNoSuchFileError,
            0,
        ] {
            let text = in_words(code);
            assert!(text.contains("file") && !text.contains("rror"), "{text}");
        }
    }

    #[test]
    #[ignore = "puts a file into the trash"]
    fn a_file_goes_to_the_trash_and_comes_back() {
        let name = format!("openctrl-test-{}.txt", std::process::id());
        let file = std::env::temp_dir().join(name);
        std::fs::write(&file, "nothing").unwrap();
        let beside = file.with_extension("beside");
        std::fs::create_dir(&beside).unwrap();
        let trashed = crate::keep::to_trash(&file, &beside).unwrap();
        assert!(!file.exists());
        assert_eq!(trashed.back().unwrap().file, file);
        std::fs::remove_file(&file).unwrap();
        std::fs::remove_dir_all(&beside).unwrap();
    }
}
