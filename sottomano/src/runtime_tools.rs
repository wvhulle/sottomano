use std::{
    env, fmt,
    path::{Path, PathBuf},
};

use serde::Deserialize;

const RUNTIME_TOOLS_TOML: &str = include_str!("../runtime-tools.toml");

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum DistroPackage {
    Packaged(String),
    Unpackaged { unpackaged: String },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum NixSource {
    Bundled(String),
    NixosService { service: String },
    UserInstalled { install: String },
}

impl fmt::Display for NixSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NixSource::Bundled(package_name) => formatter.write_str(package_name),
            NixSource::NixosService { service } => write!(formatter, "set {service}"),
            NixSource::UserInstalled { install } => write!(formatter, "install {install}"),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeTool {
    pub commands: Vec<String>,
    pub used_for: String,
    pub nix: NixSource,
    pub apt: DistroPackage,
    pub dnf: DistroPackage,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackgroundService {
    pub bus_name: String,
    pub used_for: String,
    pub apt: DistroPackage,
    pub dnf: DistroPackage,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeTools {
    #[serde(rename = "tool")]
    pub tools: Vec<RuntimeTool>,
    #[serde(rename = "service")]
    pub services: Vec<BackgroundService>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageManager {
    Apt,
    Dnf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandPresence {
    Installed(PathBuf),
    Missing,
}

impl RuntimeTools {
    #[must_use]
    pub fn bundled() -> Self {
        toml::from_str(RUNTIME_TOOLS_TOML).expect("runtime-tools.toml is valid")
    }

    #[must_use]
    pub fn packages_for(&self, package_manager: PackageManager) -> Vec<&DistroPackage> {
        let tool_packages = self.tools.iter().map(|tool| match package_manager {
            PackageManager::Apt => &tool.apt,
            PackageManager::Dnf => &tool.dnf,
        });
        let service_packages = self.services.iter().map(|service| match package_manager {
            PackageManager::Apt => &service.apt,
            PackageManager::Dnf => &service.dnf,
        });
        tool_packages.chain(service_packages).collect()
    }
}

#[must_use]
pub fn command_presence(command: &Path) -> CommandPresence {
    let Some(search_path) = env::var_os("PATH") else {
        return CommandPresence::Missing;
    };
    env::split_paths(&search_path)
        .map(|directory| directory.join(command))
        .find(|candidate| candidate.is_file())
        .map_or(CommandPresence::Missing, CommandPresence::Installed)
}

#[cfg(test)]
mod tests {
    use std::{env, path::Path};

    use super::{CommandPresence, RuntimeTools, command_presence};

    #[test]
    fn a_command_given_by_its_full_path_is_found_there() {
        let test_program = env::current_exe().unwrap();
        assert_eq!(
            command_presence(&test_program),
            CommandPresence::Installed(test_program)
        );
    }

    #[test]
    fn an_uninstalled_command_is_missing() {
        assert_eq!(
            command_presence(Path::new("sottomano-uninstalled-terminal")),
            CommandPresence::Missing
        );
    }

    #[test]
    fn sottomano_runtime_tools_lists_the_bundled_tools() {
        let runtime_tools = RuntimeTools::bundled();
        assert!(
            runtime_tools
                .tools
                .iter()
                .any(|tool| tool.commands.contains(&"nmcli".to_owned()))
        );
    }
}
