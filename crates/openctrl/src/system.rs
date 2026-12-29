//! Connects the app with the real system.

use crate::engine::{System, Then};
use crate::home::Computer;
use openctrl_cloud_speech::Before;
use openctrl_core::safety::is_messenger;
use openctrl_core::{Address, App};
use openctrl_desktop::{apps, login, microphone};
use openctrl_ui::{KnownApp, Permission};
use std::path::PathBuf;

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

    fn private(&self, app: &App) -> Option<String> {
        apps::id(&app.path).filter(|id| is_messenger(id))
    }

    fn plays(&self) -> bool {
        microphone::computer_plays()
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

/// For what is loaded to understand speech. Windows copies the folder of the settings to other computers of the person, and this
/// is too large for that.
pub fn speech_folder() -> PathBuf {
    let own = std::env::var_os("LOCALAPPDATA").filter(|_| cfg!(windows));
    let folder = own.map_or_else(settings_folder, |own| PathBuf::from(own).join("openctrl"));
    folder.join("speech")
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
