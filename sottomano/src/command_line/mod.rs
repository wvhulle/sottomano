use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_compositors::compositor_connection::{
    CompositorBackendConsumer, consumed_compiled_in_compositor,
};
use toml::ser;

mod dbus_service;
mod default_config;
mod hibernate_delay_write;
mod runtime_tool_listing;
mod secrets;
mod setup;
mod sound_listing;
pub mod system_files;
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
    #[command(
        about = "Write the system files one feature needs: udev and polkit rules, systemd units, \
                 modules-load.d and sysctl.d entries."
    )]
    SystemFiles(system_files::SystemFilesArguments),
    #[command(
        about = "Set HibernateDelaySec in a sleep.conf.d drop-in; run as root by the \
                 sottomano-hibernate-delay@ unit."
    )]
    HibernateDelay {
        #[command(subcommand)]
        action: HibernateDelayAction,
    },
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
        about = "Print the D-Bus activation file that starts the bar's user unit when a client \
                 calls one of its bus names."
    )]
    DbusService {
        #[arg(
            long,
            value_name = "NAME",
            help = "The well-known bus name the file activates."
        )]
        bus_name: String,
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

#[derive(Debug, Subcommand)]
pub enum HibernateDelayAction {
    #[command(about = "Write the hibernate delay, in whole seconds.")]
    Write { delay_seconds: u64 },
}

#[derive(Debug, thiserror::Error)]
pub enum CommandFailure {
    #[error("printing the default configuration: {0}")]
    DefaultConfig(#[from] ser::Error),
    #[error("{0}")]
    Sounds(#[from] sound_listing::SoundListingFailure),
    #[error("{0}")]
    Setup(#[from] setup::SetupFailure),
    #[error("{0}")]
    SystemFiles(#[from] system_files::SystemFileWriteFailure),
    #[error("{0}")]
    HibernateDelay(#[from] hibernate_delay_write::HibernateDelayWriteFailure),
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
            SetupCommand::SystemFiles(system_files) => Ok(system_files.write()?),
            SetupCommand::HibernateDelay {
                action: HibernateDelayAction::Write { delay_seconds },
            } => Ok(hibernate_delay_write::write(*delay_seconds)?),
            SetupCommand::IncludeSnippet { compositor } => {
                let Some(include_snippet) =
                    consumed_compiled_in_compositor(compositor, IncludeSnippetText)
                else {
                    return Err(CommandFailure::UnknownCompositor(compositor.clone()));
                };
                print!("{include_snippet}");
                Ok(())
            }
            SetupCommand::UserUnit {
                executable,
                wanted_by,
            } => {
                user_unit::print(executable, wanted_by);
                Ok(())
            }
            SetupCommand::DbusService { bus_name } => {
                dbus_service::print(bus_name);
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

struct IncludeSnippetText;

impl CompositorBackendConsumer for IncludeSnippetText {
    type Outcome = String;

    fn consume_backend<Backend: CompositorBackend>(self, backend: Backend) -> String {
        backend.include_snippet()
    }
}
