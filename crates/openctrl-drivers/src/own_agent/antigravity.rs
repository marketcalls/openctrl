//! Antigravity: the settings it is started with. From its documentation and from what version 1.6.6 did, on 2026-12-30.
//!
//! Google allows other programs to run the unmodified Antigravity over the common protocol and to give it a tool, but not to use
//! it as a mere way to its models. So the task runs in its own loop, and openctrl is the tool that it calls.

use super::acp::Prepared;
use super::home;
use serde_json::{Value, json};
use std::fs;
use std::io::Result;
use std::path::Path;
use std::process::Command;

const AGENT: &str = "openctrl";

/// An agent without the tools and the instructions that Antigravity gives to its own ones.
const ABOUT: &str = "\
---
name: openctrl
description: Works the apps on this computer.
excludeDefaultComponents: true
tools: []
---
You work the apps on this computer for the person, with the one tool that you have.
";

/// Such an agent has only these. Its own agent has many more, and starts without a word if it does not find the one of openctrl.
const COMMANDS: [&str; 4] = ["compact", "plan", "learn", "usage"];

/// With one of these, Google would charge for every use.
const KEYS: [&str; 6] = [
    "GEMINI_API_KEY",
    "GOOGLE_API_KEY",
    "GOOGLE_GENAI_API_KEY",
    "GOOGLE_GENAI_USE_VERTEXAI",
    "GOOGLE_APPLICATION_CREDENTIALS",
    "GOOGLE_CLOUD_PROJECT",
];

pub(super) fn prepare(mut command: Command, folder: &Path) -> Result<Prepared> {
    let own = home::new_folder(&folder.join("antigravity"))?;
    fs::create_dir_all(own.join("antigravity-cli"))?;
    fs::create_dir_all(own.join("config/agents"))?;
    let settings = own.join("antigravity-cli/settings.json");
    fs::write(settings, settings_without_tools().to_string())?;
    fs::write(own.join("config/mcp_config.json"), r#"{"mcpServers":{}}"#)?;
    fs::write(own.join(format!("config/agents/{AGENT}.md")), ABOUT)?;
    // Its log would hold everything that is on the screen.
    let nowhere = if cfg!(windows) { "NUL" } else { "/dev/null" };
    command
        .args(["acp", "--disable-telemetry"])
        .arg("--include-default-customizations=false")
        .args(["--log-file", nowhere, "--agent", AGENT, "--gemini-dir"])
        .arg(&own);
    for key in KEYS {
        command.env_remove(key);
    }
    Ok(Prepared {
        command,
        leaves: own,
    })
}

fn settings_without_tools() -> Value {
    json!({
        "auth": {"type": "oauth-personal"},
        "toolPermission": "strict",
        "agentMode": "default",
        "permissions": {"deny": [
            "command(*)", "read_file(*)", "write_file(*)", "read_url(*)", "execute_url(*)", "download_url(*)", "unsandboxed(*)",
        ]},
    })
}

/// openctrl's rules, and that its tool is shown to the model as a whole and not only by its name.
pub(super) fn about_session(rules: &str) -> Value {
    json!({"antigravity": {"systemPrompt": {"append": rules}, "eagerMcpServers": ["openctrl"]}})
}

/// Whether the agent of openctrl is at work. Nothing if this line does not say it.
pub(super) fn is_ours(update: &Value) -> Option<bool> {
    if update["sessionUpdate"] != "available_commands_update" {
        return None;
    }
    let mut all = update["availableCommands"].as_array()?.iter();
    Some(all.all(|command| COMMANDS.iter().any(|known| command["name"] == *known)))
}
