//! The person's own folders. Windows itself knows where they are, also if somebody has moved one of them.

use super::apps::SHELL;
use super::show;
use super::system::Programs;
use openctrl_core::folder::Folder;
use openctrl_core::screen::{Signal, Trouble};
use std::path::Path;

pub fn open(programs: &mut Programs, folder: Folder, signal: &Signal) -> Result<(), Trouble> {
    show::in_app(programs, None, Path::new(name(folder)), SHELL, signal)
}

fn name(folder: Folder) -> &'static str {
    match folder {
        Folder::Home => "shell:Profile",
        Folder::Desktop => "shell:Desktop",
        Folder::Documents => "shell:Personal",
        Folder::Downloads => "shell:Downloads",
        Folder::Pictures => "shell:My Pictures",
        Folder::Music => "shell:My Music",
        Folder::Videos => "shell:My Video",
        Folder::Trash => "shell:RecycleBinFolder",
    }
}
