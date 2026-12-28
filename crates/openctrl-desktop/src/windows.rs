//! Windows, as the task loop sees it.
//!
//! What decides something (which controls to show, whether it is still the same one, when an app is done, where a pixel is) only
//! computes, so its tests run on every system: `kind`, `tree`, `matching`, `around`, `page`, `keys`, `input`, `points`, `pixels`,
//! `quiet`, `names`. The rest talks to the system.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

mod around;
mod input;
mod keys;
mod kind;
mod matching;
mod names;
mod notice;
mod page;
mod pixels;
mod points;
mod quiet;
mod tree;

#[cfg(target_os = "windows")]
pub mod apps;
