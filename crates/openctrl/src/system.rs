//! Connects the app with the real system.

use crate::engine::{System, Then};
use crate::home::{self, Computer};
use crate::services;
use openctrl_cloud_speech::Before;
use openctrl_core::safety::is_messenger;
use openctrl_core::{Address, App};
use openctrl_desktop::{apps, language, login, microphone};
use openctrl_ui::{KnownApp, Permission};
use std::path::{Path, PathBuf};

#[derive(Clone, Default)]
pub struct ThisComputer {
    /// The language that was spoken last. Whoever listens shares it.
    pub spoken: Before,
}

impl System for ThisComputer {
    fn installed(&self) -> Vec<App> {
        apps::installed()
    }

    fn browser(&self, apps: &[App]) -> Option<App> {
        apps::browser(apps)
    }

    fn open_app(&self, app: &App, then: Then) {
        apps::open(&app.path, then);
    }

    fn open_address(&self, address: &Address, then: Then) {
        apps::visit(address, then);
    }

    fn not_understood(&self) {
        self.spoken.not_understood();
    }

    fn plays(&self) -> bool {
        microphone::computer_plays()
    }

    fn used_ais(&self) -> Vec<String> {
        home::look(&settings_folder()).map_or(vec![], |settings| services::used(&settings))
    }

    fn language(&self) -> Option<String> {
        language::of_system()
    }
}

impl Computer for ThisComputer {
    fn opens_at_login(&self) -> bool {
        login::is_on()
    }

    fn open_at_login(&self, on: bool) -> Result<(), String> {
        login::turn(on)
    }

    #[cfg(target_os = "macos")]
    fn permissions(&self) -> Vec<Permission> {
        crate::permissions::all()
    }

    #[cfg(target_os = "macos")]
    fn ask_for(&self, permission: usize) {
        crate::permissions::lead_to(permission);
    }

    /// Windows lets every app see and press the others, except those that run as administrator.
    #[cfg(target_os = "windows")]
    fn permissions(&self) -> Vec<Permission> {
        Vec::new()
    }

    #[cfg(target_os = "windows")]
    fn ask_for(&self, _: usize) {}

    fn apps(&self) -> Box<dyn FnOnce() -> Vec<KnownApp> + Send> {
        Box::new(|| {
            let known = |app: App| {
                let id = apps::id(&app.path)?;
                Some(KnownApp {
                    messenger: is_messenger(&id),
                    id,
                    name: app.name,
                })
            };
            apps::installed().into_iter().filter_map(known).collect()
        })
    }
}

/// For what is loaded to understand speech.
pub fn speech_folder() -> PathBuf {
    large_folder().join("speech")
}

/// For what is large or may not leave this computer, such as the pictures of the person. Windows copies the folder of the settings to
/// other computers of theirs.
pub fn large_folder() -> PathBuf {
    let own = std::env::var_os("LOCALAPPDATA").filter(|_| cfg!(windows));
    own.map_or_else(settings_folder, |own| PathBuf::from(own).join("openctrl"))
}

/// What the app brought along to understand speech. The folder may be missing, then there is nothing.
pub fn packed_speech_folder() -> PathBuf {
    let program = std::env::current_exe().unwrap_or_default();
    let place = packed_beside(&program, cfg!(target_os = "macos"));
    // A build for trying things lies in no package. This is where the example "packed-files" puts them.
    #[cfg(debug_assertions)]
    if !place.exists() {
        return PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/tools/speech"
        ));
    }
    place
}

/// As scripts/bundle-macos.sh and scripts/package-windows.sh put it there.
fn packed_beside(program: &Path, in_bundle: bool) -> PathBuf {
    let folder = program.parent().unwrap_or(program);
    match folder.parent().filter(|_| in_bundle) {
        Some(contents) => contents.join("Resources").join("speech"),
        None => folder.join("speech"),
    }
}

/// Where the system wants an app to keep what belongs to the person.
pub fn settings_folder() -> PathBuf {
    let folder = if cfg!(target_os = "macos") {
        std::env::home_dir().map(|home| home.join("Library/Application Support"))
    } else {
        std::env::var_os("APPDATA").map(PathBuf::from)
    };
    folder.unwrap_or_else(std::env::temp_dir).join("openctrl")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The scripts that make the packages have to agree with it.
    #[test]
    fn what_came_with_the_app_is_where_the_packages_put_it() {
        let app = Path::new("Applications")
            .join("openctrl.app")
            .join("Contents");
        let program = app.join("MacOS").join("openctrl");
        let resources = app.join("Resources");
        assert_eq!(packed_beside(&program, true), resources.join("speech"));
        let folder = Path::new("Programs").join("openctrl");
        let program = folder.join("openctrl.exe");
        assert_eq!(packed_beside(&program, false), folder.join("speech"));
        let for_mac = include_str!("../../../scripts/bundle-macos.sh");
        assert!(for_mac.contains(r#""$app/Contents/Resources/speech""#));
        let for_windows = include_str!("../../../scripts/package-windows.sh");
        assert!(for_windows.contains(r#""$work/openctrl/speech""#));
    }

    /// A test has no package around it, and neither has "cargo run".
    #[cfg(debug_assertions)]
    #[test]
    fn a_build_for_trying_things_looks_where_the_example_puts_the_files() {
        let folder = packed_speech_folder();
        assert!(folder.ends_with("target/tools/speech"), "{folder:?}");
    }
}
