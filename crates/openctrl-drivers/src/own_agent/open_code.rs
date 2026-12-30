//! OpenCode: the settings it is started with. From its documentation and from what version 2.7.0 did, on 2026-12-30.

use super::acp::Prepared;
use super::home;
use crate::Provider;
use serde_json::json;
use std::fs;
use std::io::Result;
use std::path::Path;
use std::process::Command;

/// The agent that openctrl describes. OpenCode shows it among its own ones.
pub(super) const AGENT: &str = "openctrl";

/// The last rule that fits counts.
const ABOUT: &str = r#"---
description: Works the apps on this computer.
mode: primary
permissions:
  - action: "*"
    resource: "*"
    effect: deny
  - action: "openctrl_do_steps"
    resource: "*"
    effect: allow
---
"#;
/// openctrl can wait for a person or for something that takes long.
const MOST_MILLISECONDS: u32 = 60 * 60 * 1000;

/// Its settings are found below this place. The sign-ins of the person are somewhere else, and stay as they are.
const PLACE: &str = "XDG_CONFIG_HOME";

pub(super) fn prepare(mut command: Command, folder: &Path, rules: &str) -> Result<Prepared> {
    let own = home::new_folder(&folder.join("opencode"))?;
    let agents = own.join("opencode/agents");
    fs::create_dir_all(&agents)?;
    let settings = json!({
        "$schema": "https://opencode.ai/config.json",
        "share": "disabled",
        "autoupdate": false,
        "snapshots": false,
        "lsp": false,
        "formatter": false,
        "mcp": {"timeout": {"execution": MOST_MILLISECONDS}},
        // It would send every task once more, only to find a title for it.
        "agent": {"title": {"disable": true}},
        "agents": {"title": {"disabled": true}},
    });
    fs::write(own.join("opencode/opencode.json"), settings.to_string())?;
    fs::write(
        agents.join(format!("{AGENT}.md")),
        format!("{ABOUT}{rules}\n"),
    )?;
    command.arg("acp").env(PLACE, &own);
    Ok(Prepared {
        command,
        leaves: own,
    })
}

/// It names its models as the public list does: first the service, then the model.
pub(super) fn sees(model: &str) -> Option<bool> {
    let (service, model) = model.split_once('/')?;
    Provider::listed_model(service, model)?.sees
}
