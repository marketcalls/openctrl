//! Shows the person the software that openctrl wrote for them: the folder in their code editor, a page in their browser. Only
//! folders and pages are handed over, so no program of a project ever starts here.

use crate::apps;
use openctrl_core::projects::{FOLDER, Projects, Shown, Workshop};
use openctrl_core::screen::{Running, Signal, Trouble};
use std::path::{Path, PathBuf};

pub struct Here {
    folder: PathBuf,
}

impl Here {
    /// Nothing if nobody knows the home folder of the person.
    pub fn new() -> Option<Here> {
        let folder = std::env::home_dir().filter(|home| home.is_absolute())?;
        Some(Here {
            folder: folder.join(FOLDER),
        })
    }
}

impl Workshop for Here {
    fn projects(&self) -> Projects {
        Projects::new(self.folder.clone())
    }

    fn app_for(&self, what: Shown) -> Option<Running> {
        match what {
            Shown::Folder => apps::editor().or_else(apps::file_manager),
            Shown::Page => apps::for_pages(),
        }
    }

    fn open(&self, what: &Path, app: &Running, signal: &Signal) -> Result<(), Trouble> {
        // The core has checked that already. Here a mistake there would start something.
        let is_page = || {
            let end = what.extension().and_then(|end| end.to_str());
            end.is_some_and(|end| matches!(end.to_lowercase().as_str(), "html" | "htm"))
        };
        if !what.starts_with(&self.folder) || !(what.is_dir() || what.is_file() && is_page()) {
            return Err(Trouble::Failed(
                "Only a folder or a page can be shown.".into(),
            ));
        }
        signal.check()?;
        apps::show_in(app, what, signal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_folder_or_a_page_of_a_project_is_handed_over() {
        let folder = std::env::temp_dir().join(format!("openctrl-shown-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("projects/snake")).unwrap();
        for file in [
            "projects/snake/run.command",
            "projects/snake/game.js",
            "outside.html",
        ] {
            std::fs::write(folder.join(file), "").unwrap();
        }
        let here = Here {
            folder: folder.join("projects"),
        };
        let nobody = Running {
            id: "example.there.is.no.such.app".into(),
            ..Running::default()
        };
        for file in [
            "projects/snake/run.command",
            "projects/snake/game.js",
            "outside.html",
            "projects/none.html",
        ] {
            let opened = here.open(&folder.join(file), &nobody, &Signal::default());
            assert_eq!(
                opened,
                Err(Trouble::Failed(
                    "Only a folder or a page can be shown.".into()
                )),
                "{file}"
            );
        }
        let stopped = Signal::default();
        stopped.stop();
        let opened = here.open(&folder.join("projects/snake"), &nobody, &stopped);
        assert_eq!(opened, Err(Trouble::Stopped));
        // Without the app, nothing opens in another one.
        let opened = here.open(&folder.join("projects/snake"), &nobody, &Signal::default());
        assert_eq!(opened, Err(Trouble::Gone));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Asks the system only, and opens nothing.
    #[test]
    fn there_is_always_an_app_for_a_folder_and_one_for_pages() {
        let here = Here::new().unwrap();
        for what in [Shown::Folder, Shown::Page] {
            let app = here.app_for(what).unwrap();
            assert!(
                !app.name.is_empty() && !app.id.is_empty(),
                "{what:?}: {app:?}"
            );
        }
    }
}
