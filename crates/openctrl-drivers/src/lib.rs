//! How openctrl reaches the AI that a person chose.
//!
//! The provider library writes whole requests and replies into its logs, and they hold what the person said and what was on the
//! screen, so all of its logs are left out when openctrl is built, and nobody can listen to them, not even by mistake.

use tracing::level_filters::STATIC_MAX_LEVEL;

mod bill;
mod connection;
mod decisions;
mod level;
mod list;
mod listed;
mod network;
mod offers;
mod own_agent;
mod provider;
mod reading;
mod talk;
#[cfg(test)]
mod tests;
mod thinking;
mod trouble;

// This stops the build if anything switches them on again.
const _: () = assert!(STATIC_MAX_LEVEL.into_level().is_none());

pub use connection::Connection;
pub use decisions::DecisionService;
pub use listed::{find_services, more_services};
pub use offers::Offer;
pub use own_agent::{AgentKind, NotReady, OwnAgent};
pub use provider::{BadAddress, KNOWN, Known, Model, Prices, Provider};
