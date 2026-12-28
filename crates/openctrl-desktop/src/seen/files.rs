//! Whether something runs when a file is opened, from what the system says the file is. On the screen its ending can be hidden.

/// What the system says about an item, besides its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Folder,
    /// Opens something else, and does not show what.
    Link,
    File,
}

/// Nothing if nobody knows, such as for a file without an ending or a document with macros. `name` is the whole one, with its
/// ending, and `programs` are the endings that run something on this system.
pub fn runs(item: Item, name: &str, programs: &[&str]) -> Option<bool> {
    match item {
        Item::Folder => Some(false),
        Item::Link => Some(true),
        Item::File => {
            let ending = ending(name)?;
            let is_in = |list: &[&str]| list.contains(&ending.as_str());
            match (is_in(programs), is_in(DOCUMENTS)) {
                (true, _) => Some(true),
                (false, true) => Some(false),
                (false, false) => None,
            }
        }
    }
}

/// The same for the address of a file on the Mac, where an app is a folder that looks like a file.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn runs_at(address: &str) -> Option<bool> {
    let path = address.strip_prefix("file://")?;
    // The number of a file, and not its name.
    if path.contains("/.file/") {
        return None;
    }
    let (path, is_folder) = match path.strip_suffix('/') {
        Some(path) => (path, true),
        None => (path, false),
    };
    let name = path.rsplit('/').next()?;
    // A folder with an unknown ending can be a document of an app, or a part of the system that runs.
    let is_plain = is_folder && ending(name).is_none();
    let item = if is_plain { Item::Folder } else { Item::File };
    runs(item, name, MAC)
}

/// Of several items that are opened together.
pub fn any_runs(items: &[Option<bool>]) -> Option<bool> {
    if items.contains(&Some(true)) {
        return Some(true);
    }
    let all_known = !items.is_empty() && !items.contains(&None);
    all_known.then_some(false)
}

/// In small letters. What stands after the last dot is no ending if it cannot be one, as in `Version 1.2`.
pub fn ending(name: &str) -> Option<String> {
    let (_, ending) = name.trim_end().rsplit_once('.')?;
    let is_one = ending
        .chars()
        .all(|it| it.is_ascii_alphanumeric() || it == '-');
    let has_letter = ending.chars().any(|it| it.is_ascii_alphabetic());
    (is_one && has_letter).then(|| ending.to_ascii_lowercase())
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const WINDOWS: &[&str] = &[
    // Programs
    "exe",
    "com",
    "scr",
    "pif",
    "cpl",
    "msc",
    "gadget",
    "jar",
    "xll",
    // Scripts
    "bat",
    "cmd",
    "ps1",
    "psm1",
    "vbs",
    "vbe",
    "js",
    "jse",
    "wsf",
    "wsh",
    "wsc",
    "sct",
    "hta",
    "chm",
    "py",
    "pyw",
    "pyz",
    "pl",
    "rb",
    "sh", // Installers
    "msi",
    "msp",
    "mst",
    "msix",
    "msixbundle",
    "appx",
    "appxbundle",
    "appinstaller",
    "application",
    "diagcab", // Shortcuts
    "lnk",
    "url",
    "appref-ms",
    "scf",
    "shb",
    "shs",
    "settingcontent-ms",
    // They change the system
    "reg",
    "inf",
];

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const MAC: &[&str] = &[
    // Programs
    "app",
    "action",
    "workflow",
    "prefpane",
    "saver",
    "jar", // Scripts
    "command",
    "tool",
    "terminal",
    "scpt",
    "scptd",
    "applescript",
    "sh",
    "py",
    "pyw",
    "rb",
    "pl",
    // Installers
    "pkg",
    "mpkg", // Shortcuts
    "webloc",
    "inetloc",
    "fileloc",
    "ftploc",
    "afploc",
    "shortcut",
    // They change the system
    "mobileconfig",
    "kext",
];

/// What people open every day. Everything that can bring macros along is left out.
const DOCUMENTS: &[&str] = &[
    "txt", "log", "md", "csv", "tsv", "rtf", "pdf", "epub", "doc", "docx", "xls", "xlsx", "ppt",
    "pptx", "odt", "ods", "odp", "pages", "numbers", "key", "json", "xml", "yaml", "yml", "ini",
    "htm", "html", "eml", "msg", "ics", "vcf", "jpg", "jpeg", "png", "gif", "bmp", "tif", "tiff",
    "webp", "heic", "heif", "svg", "ico", "psd", "mp3", "wav", "m4a", "aac", "flac", "ogg", "wma",
    "mp4", "m4v", "mov", "avi", "mkv", "webm", "wmv", "zip", "7z", "rar", "tar", "gz",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_known_by_its_whole_name() {
        let file = |name| runs(Item::File, name, WINDOWS);
        for name in [
            "setup.exe",
            "Setup.EXE",
            "invoice.pdf.exe",
            "invoice.js",
            "invoice.hta",
            "setup.lnk",
            "setup.reg",
            "setup.msix",
            "page.url",
            "tool.appref-ms",
        ] {
            assert_eq!(file(name), Some(true), "{name}");
        }
        for name in ["letter.txt", "Offer.PDF", "setup.exe.zip", "photo 1.2.jpg"] {
            assert_eq!(file(name), Some(false), "{name}");
        }
        for name in ["setup", "sheet.xlsm", "disk.iso", "a.b c", "", "."] {
            assert_eq!(file(name), None, "{name}");
        }
    }

    #[test]
    fn a_folder_runs_nothing_and_a_link_may() {
        assert_eq!(runs(Item::Folder, "setup.exe", WINDOWS), Some(false));
        assert_eq!(runs(Item::Link, "letter.txt", WINDOWS), Some(true));
    }

    #[test]
    fn an_app_on_the_mac_is_a_folder_and_still_runs() {
        for (address, wanted) in [
            ("file:///Volumes/Disk/Setup.app/", Some(true)),
            ("file:///Volumes/Disk/Setup.app", Some(true)),
            ("file:///Volumes/Disk/photo.jpg.app/", Some(true)),
            ("file:///Volumes/Disk/My%20page.webloc", Some(true)),
            ("file:///Volumes/Disk/run.command", Some(true)),
            ("file:///Volumes/Disk/Letters/", Some(false)),
            ("file:///Volumes/Disk/Version%201.2/", Some(false)),
            ("file:///Volumes/Disk/My%20letter.pdf", Some(false)),
            ("file:///Volumes/Disk/Story.pages/", Some(false)),
            // A script without an ending opens in the terminal.
            ("file:///Volumes/Disk/setup", None),
            ("file:///Volumes/Disk/Tool.plugin/", None),
            ("file:///.file/id=6571367.8595/", None),
            ("https://example.com/letter.pdf", None),
            ("", None),
        ] {
            assert_eq!(runs_at(address), wanted, "{address}");
        }
    }

    #[test]
    fn one_program_among_many_documents_is_enough() {
        let (document, program) = (Some(false), Some(true));
        assert_eq!(any_runs(&[document, document]), Some(false));
        assert_eq!(any_runs(&[document, program, None]), Some(true));
        assert_eq!(any_runs(&[document, None]), None);
        assert_eq!(any_runs(&[]), None);
    }
}
