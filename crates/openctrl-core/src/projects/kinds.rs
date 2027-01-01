//! Which names a project and its files can have.

use super::{LONGEST, MOST_FOLDERS, is_plain};

/// The one hidden name that is fine: the list of what to leave out when a project is given to others.
pub(super) const LEFT_OUT: &str = ".gitignore";

/// Kinds that start a program, change a setting or lead somewhere else as soon as somebody opens them, on any of the systems.
const STARTS: &str = "\
    command tool terminal app action workflow scpt scptd applescript osax service prefpane saver qlgenerator plugin bundle kext \
    framework pkg mpkg dmg iso img webloc inetloc fileloc ftploc afploc url mobileconfig configprofile provisionprofile shortcut \
    exe com scr pif bat cmd ps1 ps1xml ps2 ps2xml psc1 psc2 psd1 psm1 cdxml vbs vbe jse wsf wsh wsc ws sct hta msi msp mst msix \
    msixbundle appx appxbundle appinstaller application appref-ms gadget cpl msc reg inf lnk scf shb shs library-ms search-ms \
    searchconnector-ms settingcontent-ms theme themepack deskthemepack diagcab diagpkg diagcfg chm hlp dll ocx sys drv ax xll \
    vhd vhdx job rdp wim sh bash zsh fish csh ksh desktop kdelnk appimage run deb rpm snap flatpakref flatpakrepo jar jnlp \
    docm dotm xlsm xltm xlam pptm potm ppam ppsm sldm slk iqy accde accdb mde mdb crx xpi vsix";
/// Kinds that make an editor run something as soon as it shows the folder.
const STARTS_IN_AN_EDITOR: &str = "\
    code-workspace xcworkspace xcodeproj playground sln slnx csproj vbproj fsproj vcxproj proj props targets iml ipr iws \
    sublime-project sublime-workspace";
/// The same, by the whole name.
const NAMES: [&str; 2] = ["build.rs", "desktop.ini"];

const PRESENTATIONS: &str = "ppt pptx pps ppsx pot potx odp otp";
const DOCUMENTS: &str = "doc docx dot dotx odt ott pages";
const TABLES: &str = "xls xlsx xlsb xlt xltx ods ots numbers";

const DEVICES: [&str; 6] = ["con", "prn", "aux", "nul", "conin$", "conout$"];

const PAGES: [&str; 2] = ["html", "htm"];

/// A path inside a project, such as "index.html" or "pictures/face.png". Says for the AI why it cannot be one.
pub fn check_file(path: &str) -> Result<(), &'static str> {
    let parts: Vec<_> = path.split('/').collect();
    let (name, folders) = parts.split_last().ok_or(NO_NAME)?;
    if folders.len() > MOST_FOLDERS {
        return Err("There are too many folders inside each other.");
    }
    folders.iter().try_for_each(|folder| check_name(folder))?;
    match *name == LEFT_OUT {
        true => Ok(()),
        false => check_name(name),
    }
}

/// Of a project, a folder or a file.
pub(super) fn check_name(name: &str) -> Result<(), &'static str> {
    const FORBIDDEN: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
    if name.trim().is_empty() {
        return Err(NO_NAME);
    }
    if name.starts_with('.') {
        return Err(
            "A name cannot begin with a dot, because such files are hidden and some of them start something.",
        );
    }
    // Windows leaves these out by itself, and then it is another name.
    if name.ends_with(['.', ' ']) || !is_plain(name) || name.contains(FORBIDDEN) {
        return Err(
            "A name cannot have \\ : * ? \" < > | or a hidden sign in it, or end with a dot. Between folders stands /.",
        );
    }
    if name.chars().count() > LONGEST {
        return Err("This name is too long.");
    }
    let small = name.to_lowercase();
    if is_device(&small) {
        return Err("Windows takes this name for a device.");
    }
    let starts = |end: &str| {
        let mut all = STARTS
            .split_whitespace()
            .chain(STARTS_IN_AN_EDITOR.split_whitespace());
        all.any(|kind| kind == end)
    };
    let is_refused = small
        .rsplit_once('.')
        .is_some_and(|(_, end)| starts(end.trim()));
    if is_refused || NAMES.contains(&small.as_str()) {
        return Err(
            "A file of this kind can start something by itself, so openctrl does not write it. If the program needs one, \
                    tell the person what to type.",
        );
    }
    Ok(())
}

/// Such a file is no text, and no app opens one that was written as text. Says for the AI how to get a real one.
pub(super) fn check_is_text(file: &str) -> Result<(), &'static str> {
    let end = file.rsplit_once('.').map(|(_, end)| end.to_lowercase());
    let is_one_of = |kinds: &str| {
        kinds
            .split_whitespace()
            .any(|it| end.as_deref() == Some(it))
    };
    if is_one_of(PRESENTATIONS) {
        return Err(
            "A presentation cannot be written as text. Make it with the step make_slides, or in the presentation app if you do not \
             have that step.",
        );
    }
    if is_one_of(DOCUMENTS) {
        return Err(
            "A file of this kind cannot be written as text. Type it into the app for text documents and save it there.",
        );
    }
    if is_one_of(TABLES) {
        return Err(
            "A file of this kind cannot be written as text. Make it in the app for tables, or write a .csv file, which that app opens.",
        );
    }
    Ok(())
}

pub(super) fn is_page(file: &str) -> bool {
    let end = file.rsplit_once('.').map(|(_, end)| end.to_lowercase());
    end.is_some_and(|end| PAGES.contains(&end.as_str()))
}

/// Whatever stands behind a dot does not count: "nul.txt" is one, too.
fn is_device(small: &str) -> bool {
    let name = small.split('.').next().unwrap_or(small).trim_end();
    let is_number = |end: &str| {
        let mut letters = end.chars();
        let first = letters.next();
        letters.next().is_none()
            && first.is_some_and(|it| "123456789\u{b9}\u{b2}\u{b3}".contains(it))
    };
    let mut ports = ["com", "lpt"].iter();
    DEVICES.contains(&name) || ports.any(|port| name.strip_prefix(port).is_some_and(is_number))
}

const NO_NAME: &str = "A name is missing. Name a file such as index.html or pictures/face.png.";
