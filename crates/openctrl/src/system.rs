//! Connects the engine with the real system.

use crate::engine::{System, Then};
use openctrl_core::{Address, App};
use openctrl_desktop::apps;

pub struct ThisComputer;

impl System for ThisComputer {
    fn installed(&self) -> Vec<App> {
        apps::installed()
    }

    fn open_app(&self, app: &App, then: Then) {
        apps::open(&app.path, then);
    }

    fn open_address(&self, address: &Address, then: Then) {
        apps::visit(address, then);
    }
}
