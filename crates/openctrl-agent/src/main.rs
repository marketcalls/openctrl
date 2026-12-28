//! The small helper that a coding agent starts. It offers openctrl's tools to the agent and passes every call on to the app,
//! where the safety rules are. It cannot do anything by itself.

mod app;
mod helper;

use app::Openctrl;
use openctrl_desktop::link::Place;
use std::error::Error;
use std::process::ExitCode;
use std::sync::Arc;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // The agent reads the other output, so this is the only place for it.
            eprintln!("openctrl-agent: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let app = Arc::new(Openctrl(Place::usual()?));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let (from, to) = rmcp::transport::stdio();
    let end = runtime.block_on(helper::serve(app, from, to));
    // Not waiting for input that will never come.
    runtime.shutdown_background();
    end
}
