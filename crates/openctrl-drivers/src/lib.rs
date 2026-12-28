//! How openctrl reaches the AI that a person chose.

mod connection;
mod keys;
mod list;
mod network;
mod provider;
mod reading;
mod step;
mod talk;
#[cfg(test)]
mod tests;
mod trouble;

pub use connection::Connection;
pub use provider::{BadAddress, KNOWN, Known, Model, Prices, Provider};
