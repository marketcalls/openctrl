//! The sources of Windows.
//!
//! What only computes is tested on every system: `between`, `choice`, `draw`, `follow`, `hidden`, `mix`, `pace` and `veil`. Everything
//! else talks to Windows, and `on_screen` says how that is tried.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

mod between;
mod choice;
mod draw;
mod follow;
mod hidden;
mod mix;
mod pace;
mod veil;

#[cfg(target_os = "windows")]
mod camera;
#[cfg(target_os = "windows")]
mod capture;
#[cfg(target_os = "windows")]
mod computer;
#[cfg(target_os = "windows")]
mod ending;
#[cfg(target_os = "windows")]
mod graphics;
#[cfg(target_os = "windows")]
mod lookout;
#[cfg(target_os = "windows")]
mod news;
#[cfg(all(test, target_os = "windows"))]
mod on_screen;
#[cfg(target_os = "windows")]
mod own;
#[cfg(target_os = "windows")]
mod pages;
#[cfg(target_os = "windows")]
mod pointer;
#[cfg(target_os = "windows")]
mod quick;
#[cfg(target_os = "windows")]
mod screen;
#[cfg(target_os = "windows")]
mod sight;
#[cfg(target_os = "windows")]
mod slow;
#[cfg(target_os = "windows")]
mod sound;
#[cfg(target_os = "windows")]
mod subject;
#[cfg(target_os = "windows")]
mod system;
#[cfg(target_os = "windows")]
mod target;

#[cfg(target_os = "windows")]
pub(super) use camera::{cameras, may as may_use_the_camera};
#[cfg(target_os = "windows")]
pub(super) use system::{System, may_record_the_computer, may_record_the_screen, stamp};
