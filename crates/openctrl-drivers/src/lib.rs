//! How openctrl reaches the AI that a person chose.

mod connection;
mod list;
mod network;
mod provider;
mod reading;
mod talk;
#[cfg(test)]
mod tests;
mod trouble;

pub use connection::Connection;
pub use provider::{BadAddress, KNOWN, Known, Model, Prices, Provider};
