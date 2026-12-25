use std::{collections::HashMap, path::Path};

use serde::Deserialize;
use sottomano_app_integration::finished_commands::successful_stdout;
use tokio::{fs::read_to_string, process::Command};

const EVALUATED_VERSION: &str = "p: { storePath = p.outPath; inherit (p) version; }";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlakePin {
    Unreadable,
    MatchesGeneration,
    Moved { version: String },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluatedVersion {
    pub store_path: String,
    pub version: String,
}

#[derive(Deserialize)]
struct FlakeLock {
    root: String,
    nodes: HashMap<String, FlakeLockNode>,
}

#[derive(Deserialize)]
struct FlakeLockNode {
    #[serde(default)]
    inputs: HashMap<String, serde_json::Value>,
    #[serde(default)]
    locked: HashMap<String, serde_json::Value>,
}

pub async fn evaluate_version(installable: &str) -> Option<EvaluatedVersion> {
    let raw = successful_stdout(
        "nix",
        Command::new("nix")
            .args(["eval", "--json", installable, "--apply", EVALUATED_VERSION])
            .output()
            .await,
    )
    .inspect_err(|command_failure| {
        tracing::warn!(%installable, error = %command_failure, "nix facts: eval");
    })
    .ok()?;
    serde_json::from_str(&raw)
        .inspect_err(|parse_failure| {
            tracing::warn!(%installable, error = %parse_failure, "nix facts: version");
        })
        .ok()
}

pub async fn flake_pin(
    package_name: &str,
    nixos_flake: &Path,
    generation_revision: &str,
    generation_version: &str,
) -> FlakePin {
    let lock_path = nixos_flake.join("flake.lock");
    let raw_lock = match read_to_string(&lock_path).await {
        Ok(raw_lock) => raw_lock,
        Err(read_failure) => {
            tracing::warn!(lock_path = %lock_path.display(), error = %read_failure, "nix facts: read");
            return FlakePin::Unreadable;
        }
    };
    let Some(locked_revision) = locked_nixpkgs_revision(&raw_lock) else {
        tracing::warn!(lock_path = %lock_path.display(), "nix facts: no nixpkgs revision");
        return FlakePin::Unreadable;
    };
    if locked_revision == generation_revision {
        return FlakePin::MatchesGeneration;
    }
    let installable = format!("github:NixOS/nixpkgs/{locked_revision}#{package_name}");
    let Some(evaluated) = evaluate_version(&installable).await else {
        return FlakePin::Unreadable;
    };
    if evaluated.version == generation_version {
        FlakePin::MatchesGeneration
    } else {
        FlakePin::Moved {
            version: evaluated.version,
        }
    }
}

fn locked_nixpkgs_revision(raw_lock: &str) -> Option<String> {
    let lock: FlakeLock = serde_json::from_str(raw_lock)
        .inspect_err(|parse_failure| {
            tracing::warn!(error = %parse_failure, "nix facts: flake.lock");
        })
        .ok()?;
    let root_node = lock.nodes.get(&lock.root)?;
    let nixpkgs_node = root_node.inputs.get("nixpkgs")?.as_str()?;
    lock.nodes
        .get(nixpkgs_node)?
        .locked
        .get("rev")?
        .as_str()
        .map(str::to_owned)
}
