//! Where the program of an agent is, and how it is started.

use super::AgentKind;
use std::collections::HashSet;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex, PoisonError};

/// Whoever starts openctrl from the desktop has a short list of places for programs, and the ones where these agents are put are
/// not among them.
const BELOW_HOME: [&str; 10] = [
    ".local/bin",
    ".opencode/bin",
    "AppData/Local/agy/bin",
    ".claude/local",
    ".npm-global/bin",
    ".volta/bin",
    ".bun/bin",
    ".local/share/mise/shims",
    ".asdf/shims",
    "AppData/Roaming/npm",
];
const ANYWHERE: [&str; 3] = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"];
/// One folder for every version.
const VERSIONS: &str = ".nvm/versions/node";

pub(super) fn find(kind: AgentKind) -> Option<PathBuf> {
    find_in(kind, &places(env::home_dir().as_deref()))
}

pub(super) fn find_in(kind: AgentKind, places: &[PathBuf]) -> Option<PathBuf> {
    let name = match kind {
        AgentKind::ClaudeCode => "claude",
        AgentKind::Codex => "codex",
        AgentKind::Antigravity => "agy",
        AgentKind::OpenCode => "opencode",
    };
    let endings: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd"]
    } else {
        &[""]
    };
    let files = places.iter().flat_map(|place| {
        endings
            .iter()
            .map(move |end| place.join(format!("{name}{end}")))
    });
    files.into_iter().find(|file| is_program(file))
}

fn places(home: Option<&Path>) -> Vec<PathBuf> {
    let mut places = vec![];
    if let Some(home) = home {
        places.extend(BELOW_HOME.map(|place| home.join(place)));
        places.extend(versions(&home.join(VERSIONS)));
    }
    places.extend(ANYWHERE.map(PathBuf::from));
    let path = env::var_os("PATH").unwrap_or_default();
    places.extend(env::split_paths(&path));
    // Nobody may put a program into the folder that openctrl happens to stand in.
    places.retain(|place| place.is_absolute());
    places
}

/// The newest one first.
fn versions(folder: &Path) -> Vec<PathBuf> {
    let number = |folder: &PathBuf| -> Vec<u32> {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let numbers = name.trim_start_matches('v').split('.');
        numbers.filter_map(|number| number.parse().ok()).collect()
    };
    let folders = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut folders: Vec<PathBuf> = folders.map(|entry| entry.path()).collect();
    folders.sort_by_key(|folder| std::cmp::Reverse(number(folder)));
    folders.iter().map(|folder| folder.join("bin")).collect()
}

fn is_program(file: &Path) -> bool {
    let Ok(about) = fs::metadata(file) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        about.is_file() && about.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    about.is_file()
}

#[cfg(windows)]
pub(super) const NO_WINDOW: u32 = 0x0800_0000;

/// In an empty folder of its own, with nobody to ask, and without a window.
pub(super) fn command(program: &Path, folder: &Path) -> Result<Command, String> {
    let empty = folder.join("empty");
    fs::create_dir_all(&empty)
        .map_err(|error| format!("openctrl could not make a folder for it: {error}"))?;
    let mut command = Command::new(program);
    command
        .current_dir(empty)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(path) = path_for(program) {
        command.env("PATH", path);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(NO_WINDOW);
    }
    Ok(command)
}

/// Some of these programs are scripts, and what runs them lies beside them.
fn path_for(program: &Path) -> Option<OsString> {
    let beside = program.parent()?.to_path_buf();
    let others = places(env::home_dir().as_deref());
    env::join_paths(std::iter::once(beside).chain(others)).ok()
}

/// A long text that does not fit into a command line on every system. The same text stays in the same file.
pub(super) fn text_file(folder: &Path, text: &str) -> Result<PathBuf, String> {
    let cannot =
        |error: std::io::Error| format!("openctrl could not write down its rules: {error}");
    let file = folder.join(format!("rules-{:016x}.txt", number(text)));
    if fs::read_to_string(&file).is_ok_and(|kept| kept == text) {
        return Ok(file);
    }
    fs::create_dir_all(folder).map_err(cannot)?;
    // Two of them may do this at the same time, and nobody may read half a file.
    let new = folder.join(format!("rules-{:?}.new", std::thread::current().id()));
    fs::write(&new, text).map_err(cannot)?;
    fs::rename(&new, &file).map_err(cannot)?;
    Ok(file)
}

/// A new folder for one start of a program. Whoever starts it deletes the folder when the program has ended.
pub(super) fn new_folder(all: &Path) -> std::io::Result<PathBuf> {
    static NUMBER: AtomicU32 = AtomicU32::new(0);
    static CLEARED: LazyLock<Mutex<HashSet<PathBuf>>> = LazyLock::new(Mutex::default);
    let mut cleared = CLEARED.lock().unwrap_or_else(PoisonError::into_inner);
    // Only one openctrl runs at a time, so whatever is there before the first one belongs to one that broke off.
    if cleared.insert(all.to_path_buf()) && all.exists() {
        fs::remove_dir_all(all)?;
    }
    drop(cleared);
    let number = NUMBER.fetch_add(1, Ordering::Relaxed);
    let folder = all.join(number.to_string());
    fs::create_dir_all(&folder)?;
    Ok(folder)
}

/// The same for the same text, also after a new start.
fn number(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |number, byte| {
        (number ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}
