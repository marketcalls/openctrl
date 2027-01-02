//! A computer for tests: folders and a trash of their own, and an app that only writes down what it would open.

use super::Slides;
use super::desk::{Desk, newest_of};
use crate::job::tests::FakeTools;
use openctrl_core::folder::Folder;
use openctrl_core::safety::Rules;
use openctrl_core::screen::{Running, Signal, Trouble};
use openctrl_desktop::keep::{NotTrashed, Trashed};
use openctrl_picture::Letters;
use openctrl_ui::{Finished, Pictures};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::Duration;

pub struct Inside {
    pub root: PathBuf,
    /// Such as "Water in Slide Studio".
    pub opened: Mutex<Vec<String>>,
    pub app: Mutex<Option<Running>>,
    /// The ids of the apps that stay closed.
    pub hidden: Mutex<Vec<String>>,
    pub newest: Mutex<Option<Finished>>,
    /// The library in which the newest one is looked for instead.
    pub pictures: Mutex<Option<Arc<dyn Pictures>>>,
    pub trash_is_shut: Mutex<bool>,
}

/// Its folder goes with it.
#[derive(Clone)]
pub struct Computer(pub Arc<Inside>);

impl Drop for Inside {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Default for Computer {
    fn default() -> Computer {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("openctrl-test-{}-slides-{number}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&root);
        for folder in ["documents", "downloads", "trash"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        Computer(Arc::new(Inside {
            root,
            opened: Mutex::default(),
            app: Mutex::new(Some(studio())),
            hidden: Mutex::default(),
            newest: Mutex::default(),
            pictures: Mutex::default(),
            trash_is_shut: Mutex::default(),
        }))
    }
}

/// An app that shows presentations.
pub fn studio() -> Running {
    Running {
        name: "Slide Studio".into(),
        id: "com.example.slides".into(),
        pid: 0,
    }
}

impl Computer {
    /// As after openctrl has started.
    pub fn slides(&self) -> Arc<Slides> {
        let folder = self.0.root.join("openctrl");
        Arc::new(Slides::with(&folder, Box::new(self.clone())))
    }

    pub fn documents(&self) -> PathBuf {
        self.0.root.join("documents")
    }

    /// The names of the files in this folder, such as "documents".
    pub fn files(&self, folder: &str) -> Vec<String> {
        let files = fs::read_dir(self.0.root.join(folder));
        let names = files.into_iter().flatten().flatten();
        let mut names: Vec<_> = names
            .map(|it| it.file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    pub fn opened(&self) -> Vec<String> {
        self.0.opened.lock().unwrap().clone()
    }

    /// The app is in front as soon as it has the next file, with the name of that above its window. Before, something else is.
    pub fn shows_what_opens(&self, tools: &FakeTools) {
        *tools.0.front_id.lock().unwrap() = None;
        *tools.0.shown.lock().unwrap() = None;
        let (shows, computer) = (tools.0.clone(), self.clone());
        let opened = self.opened().len();
        std::thread::spawn(move || {
            while computer.opened().len() == opened {
                sleep(Duration::from_millis(2));
            }
            let newest = computer.opened().pop();
            let name = newest.and_then(|it| Some(it.split_once(" in ")?.0.to_owned()));
            *shows.shown.lock().unwrap() = name;
            *shows.front_id.lock().unwrap() = Some(studio().id);
        });
    }
}

impl Desk for Computer {
    fn folders(&self) -> Vec<(Folder, PathBuf)> {
        vec![
            (Folder::Documents, self.documents()),
            (Folder::Downloads, self.0.root.join("downloads")),
        ]
    }

    fn app_for(&self, _: Option<&str>) -> Option<Running> {
        self.0.app.lock().unwrap().clone()
    }

    fn names_of_apps(&self) -> Vec<String> {
        let app = self.0.app.lock().unwrap();
        app.iter().map(|it| it.name.clone()).collect()
    }

    fn open(&self, file: &Path, app: &Running, _: &Signal) -> Result<(), Trouble> {
        let opened = format!("{} in {}", super::called(file), app.name);
        self.0.opened.lock().unwrap().push(opened);
        Ok(())
    }

    fn rules(&self) -> Option<Rules> {
        Some(Rules {
            hidden: self.0.hidden.lock().unwrap().clone(),
            agent: None,
        })
    }

    fn to_trash(&self, file: &Path) -> Result<Trashed, NotTrashed> {
        if *self.0.trash_is_shut.lock().unwrap() {
            return Err(NotTrashed::NoTrash);
        }
        let trash = self.0.root.join("trash");
        Trashed::put(file, &self.0.root.join("nowhere"), |file| {
            let there = trash.join(file.file_name().unwrap());
            fs::rename(file, &there).unwrap();
            Ok(Some(there))
        })
    }

    fn letters(&self) -> Letters {
        Letters::none()
    }

    fn newest_picture(&self) -> Result<Option<Finished>, String> {
        let pictures = self.0.pictures.lock().unwrap();
        match &*pictures {
            Some(pictures) => newest_of(&**pictures),
            None => Ok(self.0.newest.lock().unwrap().clone()),
        }
    }
}
