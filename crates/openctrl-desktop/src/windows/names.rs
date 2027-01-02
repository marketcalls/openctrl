//! What apps, windows and menu items are called on Windows, so that the same app always has the same id.
//!
//! An app from the store has an id of its own, `Family_hash!App`, which only its maker can sign. All others are known by the
//! file that runs, such as `notepad.exe`, in small letters. The folder does not count, because it differs from computer to
//! computer.

use super::keys::shortcut;
use super::kind::tidy;
use super::points::Area;

/// The part after the last slash, in small letters.
pub fn program_id(path: &str) -> String {
    let path = path.trim_end_matches(['\\', '/']);
    path.rsplit(['\\', '/'])
        .next()
        .unwrap_or_default()
        .to_lowercase()
}

/// Without the folder and the ending, if nothing better is known.
pub fn program_name(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or_default();
    let end = file.len().saturating_sub(4);
    match file.get(end..) {
        Some(ending) if ending.eq_ignore_ascii_case(".exe") => file[..end].into(),
        _ => file.into(),
    }
}

/// The program behind an entry of the Start menu. Some entries start a helper first, which looks for updates and then starts
/// the real one: `Update.exe --processStart mail.exe`.
pub fn started_by(target: &str, arguments: &str) -> String {
    let mut words = arguments.split_whitespace();
    let real = words
        .find(|it| it.eq_ignore_ascii_case("--processStart"))
        .and_then(|_| words.next());
    match real {
        Some(real) if program_id(target) == "update.exe" => program_id(real.trim_matches('"')),
        _ => program_id(target),
    }
}

/// Whether an entry of the Start menu opens something particular in its program, such as a folder, a page or a private window.
/// Then the other windows of the program are not what the person means. If in doubt it does.
pub fn opens_a_part(target: &str, arguments: &str) -> bool {
    let is_helper = started_by(target, arguments) != program_id(target);
    !is_helper && !arguments.trim().is_empty()
}

/// The id of an entry of the Start menu. `started` is the program that it starts, if it says so.
pub fn id_of_entry(entry: &str, started: Option<&str>) -> String {
    // Some lead to a part of Windows instead, which has a number for a name.
    let started = started.filter(|it| !it.starts_with("::"));
    match started {
        // An entry that starts a file is no app from the store, whatever id it gives itself.
        Some(started) => started.into(),
        None if entry.eq_ignore_ascii_case(FOLDERS) => "explorer.exe".into(),
        None if is_from_store(entry) || !entry.contains('\\') => entry.to_lowercase(),
        None => program_id(entry),
    }
}

/// What the Start menu calls the file manager.
pub const FOLDERS: &str = "Microsoft.Windows.Explorer";

/// Whether this looks like the id of an app from the store: the name of its package, 13 letters that stand for who signed it,
/// and the app in it. Any program can give itself such an id, so this alone proves nothing.
pub fn is_from_store(id: &str) -> bool {
    let Some((family, app)) = id.split_once('!') else {
        return false;
    };
    let signed = family.rsplit_once('_').map_or("", |it| it.1);
    let is_signed = signed.len() == 13 && signed.chars().all(|it| it.is_ascii_alphanumeric());
    is_signed && !app.is_empty() && !id.contains('\\')
}

/// Whether a browser shows this window for an app of its own, one that a person made out of a website. `entry` is what the window
/// says it belongs to, and `program` the id of what really runs. Some browsers only give such an app a number, others make an
/// app for the store out of it.
pub fn is_made_of_a_website(entry: &str, program: &str) -> bool {
    entry.contains("._crx_") || is_from_store(entry) && !is_from_store(program)
}

/// Whether a program lies in the folder of its package. One that an app from the store started counts for Windows as that app
/// too, although it can be anything.
pub fn is_in_package(program: &str, folder: &str, package: &str) -> bool {
    let (program, folder) = (program.to_lowercase(), folder.to_lowercase());
    let folder = format!("{}\\", folder.trim_end_matches('\\'));
    // Apps can be moved to another drive, and Windows still names the first one.
    let moved = format!("\\windowsapps\\{}\\", package.to_lowercase());
    let on_drive = program.get(2..).unwrap_or_default();
    folder.len() > 1 && program.starts_with(&folder)
        || !package.is_empty() && on_drive.starts_with(&moved)
}

/// What Windows knows about a window besides its place.
#[derive(Clone, Debug, Default)]
pub struct Traits {
    pub visible: bool,
    /// Exists, but the system shows it nowhere: it is on another virtual desktop, or its app sleeps.
    pub cloaked: bool,
    /// It is on another virtual desktop. Takes a moment to find out, so it says so only where that matters.
    pub elsewhere: bool,
    pub has_owner: bool,
    /// Of the kinds that the task bar leaves out.
    pub is_tool: bool,
    pub never_active: bool,
    /// Meant for the task bar although it is one of these kinds.
    pub is_app: bool,
    pub titled: bool,
    pub class: String,
}

/// Whether this is the part of Windows that shows the web pages inside of other apps.
pub fn shows_pages(program: &str) -> bool {
    program == "msedgewebview2.exe"
}

/// Whether an invisible window with a page is a part of the app window directly below it, although it belongs to another process
/// and has no owner. `starter` is who started the process of the page, and `app` the process of the window below.
///
/// What a person sees there is that app. So all of it has to fit: a page of another app that only lies over this one is none of it.
pub fn is_page_of(program: &str, starter: u32, page: Area, app: u32, window: Area) -> bool {
    let is_inside = window.left <= page.left
        && window.top <= page.top
        && window.right >= page.right
        && window.bottom >= page.bottom;
    shows_pages(program) && starter != 0 && starter == app && !page.is_empty() && is_inside
}

/// Whether a person would call it a window: what the task bar shows on this desktop.
pub fn is_app_window(window: &Traits) -> bool {
    window.visible
        && !window.cloaked
        && window.titled
        && !is_part_of_system(&window.class)
        && (window.is_app || !(window.has_owner || window.is_tool || window.never_active))
}

/// Whether the title of a window names this file, which comes without its ending. "Water (2)" is another file than "Water".
pub fn says_file(title: &str, file: &str) -> bool {
    let is_number = |after: &str| {
        let number = after.strip_prefix(" (");
        number.is_some_and(|it| it.starts_with(|sign: char| sign.is_ascii_digit()))
    };
    !file.is_empty()
        && title.match_indices(file).any(|(at, _)| {
            let (before, after) = (&title[..at], &title[at + file.len()..]);
            let is_whole = !before.ends_with(char::is_alphanumeric)
                && !after.starts_with(char::is_alphanumeric);
            is_whole && !is_number(after)
        })
}

/// The same, also on another virtual desktop. An app from the store that a person has closed looks almost like that, and has no
/// window any more.
pub fn is_app_window_anywhere(window: &Traits) -> bool {
    is_app_window(&Traits {
        cloaked: window.cloaked && !window.elsewhere,
        ..window.clone()
    })
}

/// Something that opened beside the window in front and belongs to it, such as a menu. Nobody can find it inside the window. The
/// task bar belongs to the program of the folder windows, but it is always there.
pub fn is_popup(window: &Traits) -> bool {
    let hint = window.class.to_lowercase().contains("tooltip");
    window.visible
        && !window.cloaked
        && !window.is_app
        && !hint
        && !is_part_of_system(&window.class)
        && (window.class == MENU || window.has_owner || window.is_tool || window.never_active)
}

/// A classic menu while it is open.
pub const MENU: &str = "#32768";
/// A classic dialog.
pub const DIALOG: &str = "#32770";

/// The desktop and the task bar. To close one of them means to shut down the computer.
pub fn is_part_of_system(class: &str) -> bool {
    matches!(
        class,
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    )
}

/// What Windows shows in the place of a window whose app does not answer any more: a copy of how it looked last. It belongs to Windows,
/// and nobody says whose window it stands for, see
/// <https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-ishungappwindow>.
pub fn is_stand_in(class: &str) -> bool {
    class == "Ghost"
}

/// The task bar with its small pictures, and what shows all windows side by side. A click there goes to another window.
pub fn lists_windows(class: &str) -> bool {
    matches!(
        class,
        "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "TaskListThumbnailWnd"
            | "MultitaskingViewFrame"
            | "XamlExplorerHostIslandWindow"
    )
}

/// The name of a classic menu item and the keys beside it. `&` marks the letter to press while the menu is open.
pub fn menu_text(text: &str) -> (String, &str) {
    let (name, keys) = text.split_once('\t').unwrap_or((text, ""));
    let mut plain = String::with_capacity(name.len());
    let mut letters = name.chars();
    while let Some(letter) = letters.next() {
        // Two of them stand for a real one.
        plain.extend(if letter == '&' {
            letters.next()
        } else {
            Some(letter)
        });
    }
    (tidy(&plain, 200), keys.trim())
}

/// Menus that an app draws itself have the keys behind the name, such as "New Terminal Ctrl+Shift+`". Some need two shortcuts one
/// after the other.
pub fn without_keys(title: &str) -> &str {
    let mut name = title.trim_end();
    while let Some((before, last)) = name.rsplit_once(' ') {
        if before.trim().is_empty() || !are_keys(last) {
            break;
        }
        name = before.trim_end();
    }
    name
}

/// A letter alone, as in "Vitamin C", belongs to the name.
fn are_keys(text: &str) -> bool {
    let is_function_key = |key: &str| {
        let number = key.strip_prefix('f').and_then(|it| it.parse().ok());
        number.is_some_and(|it: u8| (1..=12).contains(&it))
    };
    shortcut(text).is_some_and(|it| it.main || it.alt || it.other || is_function_key(&it.key))
}

/// The dots at the end only say that a question follows, and nobody can hear or type them reliably. The keys count for neither, but
/// two entries with other keys are not the same.
pub fn is_called(title: &str, name: &str) -> bool {
    let plain = |text: &str| {
        let text = tidy(text, 200).to_lowercase();
        text.trim_end_matches(['.', '\u{2026}', ' ']).to_string()
    };
    let (whole, wanted) = (plain(title), plain(name));
    !name.trim().is_empty()
        && (whole == wanted
            || plain(without_keys(title)) == wanted
            || whole == plain(without_keys(name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Measured in a chat app: its page is a window of its own in front of everything, without an owner, and takes the keys.
    #[test]
    fn the_page_of_an_app_counts_as_this_app_only_if_everything_fits() {
        let area = |left, top, right, bottom| Area {
            left,
            top,
            right,
            bottom,
        };
        let (page, window) = (area(0, 0, 1920, 1032), area(-8, -8, 1928, 1040));
        let program = "msedgewebview2.exe";
        assert!(is_page_of(program, 7, page, 7, window));
        assert!(!is_page_of("chat.exe", 7, page, 7, window), "any program");
        assert!(!is_page_of(program, 8, page, 7, window), "of another app");
        assert!(!is_page_of(program, 0, page, 0, window), "nobody knows");
        let beside = area(1000, 0, 2920, 1032);
        assert!(!is_page_of(program, 7, beside, 7, window), "hangs out");
        assert!(
            !is_page_of(program, 7, area(0, 0, 0, 0), 7, window),
            "empty"
        );
    }

    #[test]
    fn an_item_is_found_with_and_without_its_dots_but_not_by_half_a_name() {
        assert!(is_called("Save As…", "Save As..."));
        assert!(is_called("Save As…", "save as"));
        assert!(!is_called("Save As…", "Save"));
        assert!(!is_called("", ""));
    }

    /// Otherwise the wrong presentation would come to the front as soon as two of them are open.
    #[test]
    fn a_window_names_its_file_and_no_other_one() {
        for title in [
            "Water - Example Deck",
            "Water.pptx - Example Deck",
            "Example Deck - [Water.pptx]",
            "Water",
        ] {
            assert!(says_file(title, "Water"), "{title}");
        }
        for title in [
            "Water (2).pptx - Example Deck",
            "Waterfall",
            "Example Deck",
            "",
        ] {
            assert!(!says_file(title, "Water"), "{title}");
        }
        assert!(says_file("Water (2) - Example Deck", "Water (2)"));
        assert!(!says_file("Example Deck", ""));
        assert!(says_file("जल प्रदूषण.pptx", "जल प्रदूषण"));
    }

    /// Code editors draw their menus themselves and write the keys behind the name.
    #[test]
    fn an_item_is_found_without_the_keys_behind_its_name() {
        for (title, name) in [
            ("New Terminal Ctrl+Shift+`", "New Terminal"),
            ("Open Folder... Ctrl+K Ctrl+O", "open folder"),
            ("Start Debugging F5", "Start Debugging"),
            ("Zoom In Ctrl+=", "Zoom In"),
            ("Go Back Alt+LeftArrow", "Go Back"),
            ("New Terminal", "New Terminal Ctrl+Shift+`"),
        ] {
            assert!(is_called(title, name), "{title}, {name}");
        }
        for (title, name) in [
            ("Split Terminal Ctrl+Shift+5", "New Terminal"),
            ("New Terminal Window Ctrl+N", "New Terminal"),
            ("Vitamin C", "Vitamin"),
            ("Map F1", "Map F2"),
            ("Ctrl+S", ""),
            ("Terms + Conditions", "Terms"),
        ] {
            assert!(!is_called(title, name), "{title}, {name}");
        }
        assert_eq!(without_keys("New Terminal Ctrl+Shift+`"), "New Terminal");
        assert_eq!(without_keys("Ctrl+S"), "Ctrl+S");
    }

    #[test]
    fn a_menu_item_is_read_without_its_marks_and_with_its_keys() {
        let read = |text| menu_text(text);
        assert_eq!(read("&Save\tCtrl+S"), ("Save".into(), "Ctrl+S"));
        assert_eq!(read("Save &As..."), ("Save As...".into(), ""));
        assert_eq!(read("Cut && Paste"), ("Cut & Paste".into(), ""));
        assert_eq!(read("Copy(&C)"), ("Copy(C)".into(), ""));
        assert_eq!(read(""), (String::new(), ""));
    }

    #[test]
    fn a_program_has_the_same_id_wherever_it_is_installed() {
        assert_eq!(
            program_id("C:\\Program Files\\Notes\\Notes.EXE"),
            "notes.exe"
        );
        assert_eq!(program_id("D:/tools/notes.exe"), "notes.exe");
        assert_eq!(program_id("notes.exe"), "notes.exe");
        assert_eq!(program_id(""), "");
        assert_eq!(program_name("C:\\Notes\\My Notes.exe"), "My Notes");
        assert_eq!(program_name("é.exe"), "é");
        assert_eq!(program_name("éé"), "éé");
    }

    /// Otherwise an app that the person hides in the settings would not be the one that openctrl sees running.
    #[test]
    fn an_entry_that_starts_a_helper_first_is_known_by_the_real_program() {
        let helper = "C:\\Apps\\chat\\Update.exe";
        assert_eq!(started_by(helper, "--processStart Chat.exe"), "chat.exe");
        assert_eq!(
            started_by(helper, "--processStart \"Chat.exe\""),
            "chat.exe"
        );
        assert_eq!(started_by(helper, ""), "update.exe");
        assert_eq!(
            started_by("C:\\chat.exe", "--processStart a.exe"),
            "chat.exe"
        );
    }

    #[test]
    fn an_entry_that_opens_a_folder_or_a_page_does_not_stand_for_all_windows_of_the_program() {
        let part = |arguments| opens_a_part("C:\\Programs\\web.exe", arguments);
        for arguments in [
            "C:\\Letters",
            "https://example.com/",
            "--app-id=abc",
            "--private",
            "/name Sound",
        ] {
            assert!(part(arguments), "{arguments}");
        }
        assert!(!part(""));
        assert!(!part(" "));
        // This one only looks for updates first.
        let helper = "C:\\Chat\\Update.exe";
        assert!(!opens_a_part(helper, "--processStart chat.exe"));
    }

    /// Its entry leads to a part of Windows and not to a file.
    #[test]
    fn the_file_manager_in_the_start_menu_is_the_program_that_shows_the_folders() {
        let part = "::{52205fd8-5dfb-447d-801a-d0b52f2e83e1}";
        for target in [None, Some(part)] {
            let id = id_of_entry("Microsoft.Windows.Explorer", target);
            assert_eq!(id, "explorer.exe", "{target:?}");
        }
        // Any program can call itself so.
        let other = id_of_entry("Microsoft.Windows.Explorer", Some("other.exe"));
        assert_eq!(other, "other.exe");
        assert_eq!(id_of_entry("{6D809377}\\Notes.exe", None), "notes.exe");
        assert_eq!(id_of_entry("Example.Panel", None), "example.panel");
        let store = "Example.Mail_8wekyb3d8bbwe!App";
        assert_eq!(id_of_entry(store, None), store.to_lowercase());
        assert_eq!(id_of_entry(store, Some("other.exe")), "other.exe");
    }

    #[test]
    fn an_app_from_the_store_is_told_from_a_program() {
        assert!(is_from_store("Example.Mail_8wekyb3d8bbwe!App"));
        assert!(!is_from_store("notes.exe"));
        assert!(!is_from_store("{6D809377}\\Wow!_\\notes.exe"));
        assert!(!is_from_store("Wow!"));
        // Something that a program made up for itself.
        assert!(!is_from_store("Example_Mail!App") && !is_from_store("_!App"));
    }

    #[test]
    fn an_app_made_of_a_website_is_told_from_the_browser_that_shows_it() {
        let is_website = |entry| is_made_of_a_website(entry, "browser.exe");
        assert!(is_website("browser._crx_fmgjjmmmlfnkbppnca"));
        assert!(is_website("www.example.com-5c1b_8wekyb3d8bbwe!app"));
        for own in ["", "browser", "browser.userdata.profile1", "308046b0af4a"] {
            assert!(!is_website(own), "{own}");
        }
        let mail = "example.mail_8wekyb3d8bbwe!app";
        assert!(!is_made_of_a_website(mail, mail));
    }

    #[test]
    fn a_program_that_an_app_from_the_store_started_is_not_that_app() {
        let folder = "C:\\Program Files\\WindowsApps\\Mail_1.0_x64__8wekyb3d8bbwe";
        let is_in = |program: &str| is_in_package(program, folder, "Mail_1.0_x64__8wekyb3d8bbwe");
        assert!(is_in(&format!("{folder}\\bin\\mail.exe")));
        let other_drive = "D:\\WindowsApps\\mail_1.0_x64__8WEKYB3D8BBWE\\mail.exe";
        assert!(is_in(other_drive));
        // Whoever can write a file can give its folder any name.
        assert!(!is_in(
            "C:\\Downloads\\Mail_1.0_x64__8wekyb3d8bbwe\\mail.exe"
        ));
        assert!(!is_in("C:\\Windows\\regedit.exe"));
        assert!(!is_in(&format!("{folder}2\\mail.exe")));
        assert!(!is_in_package("C:\\mail.exe", "", ""));
    }

    fn window(class: &str) -> Traits {
        Traits {
            visible: true,
            titled: true,
            class: class.into(),
            ..Traits::default()
        }
    }

    #[test]
    fn the_task_bar_and_the_desktop_are_no_windows_to_close() {
        assert!(is_app_window(&window("Notes")));
        for class in ["Progman", "WorkerW", "Shell_TrayWnd"] {
            assert!(!is_app_window(&window(class)), "{class}");
        }
    }

    #[test]
    fn a_click_into_the_task_bar_goes_to_another_window() {
        for class in ["Shell_TrayWnd", "MultitaskingViewFrame"] {
            assert!(lists_windows(class), "{class}");
        }
        // The desktop is one itself.
        for class in ["Progman", "WorkerW", MENU, "Notes", ""] {
            assert!(!lists_windows(class), "{class}");
        }
    }

    #[test]
    fn a_window_is_what_the_task_bar_shows() {
        type Change = fn(&mut Traits);
        let changes: [Change; 5] = [
            |it| it.visible = false,
            |it| it.cloaked = true,
            |it| it.titled = false,
            |it| it.has_owner = true,
            |it| it.is_tool = true,
        ];
        for change in changes {
            let mut window = window("Notes");
            change(&mut window);
            assert!(!is_app_window(&window), "{window:?}");
        }
        let mut marked = window("Notes");
        (marked.has_owner, marked.is_app) = (true, true);
        assert!(is_app_window(&marked));
    }

    /// It can be opened and closed by its name. Otherwise a second one would start here.
    #[test]
    fn a_window_on_another_desktop_is_open_and_an_app_that_sleeps_is_not() {
        let mut away = window("Mail");
        away.cloaked = true;
        assert!(!is_app_window_anywhere(&away));
        away.elsewhere = true;
        assert!(is_app_window_anywhere(&away));
        // Nobody sees it here.
        assert!(!is_app_window(&away) && !is_popup(&away));
        assert!(is_app_window_anywhere(&window("Mail")));
        for class in ["Progman", "Shell_TrayWnd"] {
            away.class = class.into();
            assert!(!is_app_window_anywhere(&away), "{class}");
        }
    }

    #[test]
    fn a_menu_belongs_to_the_window_in_front_and_a_second_window_does_not() {
        assert!(is_popup(&window(MENU)));
        assert!(!is_popup(&window("Notes")));
        let mut hint = window("tooltips_class32");
        hint.is_tool = true;
        assert!(!is_popup(&hint));
    }

    /// They belong to the same program as the folder windows and always lie above them. Windows shows them in no list, so they
    /// are of the kinds that menus are of.
    #[test]
    fn the_task_bar_and_the_desktop_did_not_open_beside_a_window() {
        for class in [
            "Progman",
            "WorkerW",
            "Shell_TrayWnd",
            "Shell_SecondaryTrayWnd",
        ] {
            let mut part = window(class);
            (part.is_tool, part.never_active) = (true, true);
            assert!(!is_popup(&part), "{class}");
        }
    }
}
