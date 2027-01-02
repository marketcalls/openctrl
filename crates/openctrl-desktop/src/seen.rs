//! What is seen of a window: what it holds, what of it belongs together, and whether something is still the same.
//!
//! The Mac and Windows read their windows each in their own way. Everything that decides something with what was read stands
//! here once, so that a correction for safety counts on both. It only computes, so its tests need no screen and run everywhere.
#![cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]

pub mod ads;
pub mod aim;
pub mod around;
pub mod clock;
pub mod drawing;
pub mod files;
pub mod focus;
pub mod look;
pub mod matching;
pub mod menus;
pub mod more;
pub mod near;
pub mod number;
pub mod page;
pub mod places;
pub mod quiet;
pub mod reading;
pub mod selected;
pub mod shown;
pub mod terminal;
pub mod tree;
pub mod typed;
pub mod words;
