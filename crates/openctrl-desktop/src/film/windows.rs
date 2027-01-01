//! The sources of Windows.
//!
//! What only computes is tested on every system: `choice`, `draw`, `pace` and `veil`. Everything else talks to Windows.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

mod choice;
mod draw;
mod pace;
mod veil;

#[cfg(target_os = "windows")]
mod system;

#[cfg(target_os = "windows")]
pub(super) use system::*;
