use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use sottomano_compositors::compositor_connection::CompositorKind;
use toml::ser;

mod default_config;
mod runtime_tool_listing;
mod secrets;
mod setup;
mod sound_listing;
mod user_unit;

#[derive(Debug, Parser)]
#[command(
    name = "sottomano",
    version,
    about = "Desktop shell for niri, sway and Hyprland: two panels with hoverable readings.",
    long_about = "Desktop shell for niri, sway and Hyprland: two panels with hoverable readings. \
                  Without a subcommand it starts the shell; the subcommands describe its setup \
                  instead."
)]
pub struct CommandLine {
    #[command(subcommand)]
    pub setup_command: Option<SetupCommand>,
}

#[derive(Debug, Subcommand)]
pub enum SetupCommand {
    #[command(about = "Print every configuration key with its default value as TOML.")]
    DefaultConfig,
    #[command(
        about = "List the [secrets] keys the shell reads, what each is for and whether its file \
                 is present."
    )]
    Secrets,
    #[command(
        about = "Print the line that includes the window styling rules the bar writes, for the \
                 compositor's own config."
    )]
    IncludeSnippet { compositor: String },
    #[command(about = "Print the systemd user unit that starts the bar.")]
    UserUnit {
        #[arg(
            long,
            value_name = "PATH",
            help = "The sottomano executable the unit starts."
        )]
        executable: PathBuf,
        #[arg(
            long,
            default_value = "graphical-session.target",
            help = "The target that starts the unit."
        )]
        wanted_by: String,
    },
    #[command(
        about = "List the commands the widgets run, whether each is on PATH, and the background \
                 services they read."
    )]
    RuntimeTools {
        #[arg(long, help = "List only the commands missing from PATH.")]
        missing: bool,
    },
    #[command(
        about = "List sound themes, their sound names and the sound each notification category \
                 plays."
    )]
    Sounds {
        #[command(subcommand)]
        listing: sound_listing::SoundListing,
    },
    #[command(about = "Set up the system pieces the widgets read on a distribution.")]
    Setup {
        #[command(subcommand)]
        distro: setup::DistroSetupCommand,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum CommandFailure {
    #[error("printing the default configuration: {0}")]
    DefaultConfig(#[from] ser::Error),
    #[error("{0}")]
    Sounds(#[from] sound_listing::SoundListingFailure),
    #[error("{0}")]
    Setup(#[from] setup::SetupFailure),
    #[error("no compositor named {0} is built into this sottomano")]
    UnknownCompositor(String),
}

impl SetupCommand {
    pub fn print(&self, config_home: &Path) -> Result<(), CommandFailure> {
        match self {
            SetupCommand::DefaultConfig => Ok(default_config::print()?),
            SetupCommand::Secrets => {
                secrets::print(config_home);
                Ok(())
            }
            SetupCommand::IncludeSnippet { compositor } => {
                let Some(compositor_kind) = CompositorKind::compiled_in_named(compositor) else {
                    return Err(CommandFailure::UnknownCompositor(compositor.clone()));
                };
                print!("{}", compositor_kind.include_snippet());
                Ok(())
            }
            SetupCommand::UserUnit {
                executable,
                wanted_by,
            } => {
                user_unit::print(executable, wanted_by);
                Ok(())
            }
            SetupCommand::RuntimeTools { missing } => {
                runtime_tool_listing::print(if *missing {
                    runtime_tool_listing::ToolListing::MissingOnly
                } else {
                    runtime_tool_listing::ToolListing::Every
                });
                Ok(())
            }
            SetupCommand::Sounds { listing } => Ok(listing.print(config_home)?),
            SetupCommand::Setup { distro } => Ok(setup::run(distro)?),
        }
    }
}
