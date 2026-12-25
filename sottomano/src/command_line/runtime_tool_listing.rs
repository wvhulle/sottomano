use std::path::Path;

use sottomano_compositor_model::program_launches::{CommandPresence, command_presence};

use crate::runtime_tools::{DistroPackage, RuntimeTool, RuntimeTools};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolListing {
    Every,
    MissingOnly,
}

pub fn print(listing: ToolListing) {
    let runtime_tools = RuntimeTools::bundled();
    for tool in &runtime_tools.tools {
        for command in &tool.commands {
            match command_presence(Path::new(command)) {
                CommandPresence::Installed(_) => {
                    if listing == ToolListing::Every {
                        println!("{command}\tfound\t{}", tool.used_for);
                    }
                }
                CommandPresence::Missing => println!(
                    "{command}\tmissing\t{} ({})",
                    tool.used_for,
                    package_hint(tool)
                ),
            }
        }
    }
    if listing == ToolListing::Every {
        for service in &runtime_tools.services {
            println!("{}\tservice\t{}", service.bus_name, service.used_for);
        }
    }
}

fn distro_hint(package_manager: &str, package: &DistroPackage) -> String {
    match package {
        DistroPackage::Packaged(package_name) => format!("{package_manager}: {package_name}"),
        DistroPackage::Unpackaged { unpackaged } => format!("{package_manager}: {unpackaged}"),
    }
}

fn package_hint(tool: &RuntimeTool) -> String {
    format!(
        "nix: {}, {}, {}",
        tool.nix,
        distro_hint("apt", &tool.apt),
        distro_hint("dnf", &tool.dnf)
    )
}
