mod appearance_control_link;
mod bus_connection_updates;
mod command_line;
mod compact_tokio_executor;
mod compositor_updates;
mod config_adoption;
mod desktop_panels;
mod desktop_shell;
pub mod group_menus;
pub mod hover_cards;
mod message_dispatch;
mod message_subscriptions;
pub mod notification_toasts;
mod panel_contents;
pub mod process_diagnostics;
mod quiet_control_link;
mod runtime_tools;
mod screen_outputs;
mod shell_integration_updates;
mod shell_interactions;
mod shell_launch;
mod shell_message;
mod shell_requests;

use std::{
    env::{self, VarError},
    io,
    process::ExitCode,
    sync::Arc,
};

use clap::Parser;
use command_line::CommandLine;
use desktop_shell::WaylandLink;
use iced_exwlshell::settings::{ExWlSettings, LayerShellSettings, StartMode};
use shell_launch::DesktopShellLaunch;
use sottomano_compositors::compositor_connection::consumed_running_compositor;
use sottomano_surfaces::shell_theme::themed_text::resolved_font_faces;
use sottomano_system_readings::sqlite_state_store::migrate_state_store;
use sottomano_toml_config::{Config, ConfigFile, SecretPaths};
use tracing_chrome::{ChromeLayerBuilder, FlushGuard};
use tracing_subscriber::{
    EnvFilter, Layer, fmt, fmt::format::FmtSpan, layer::SubscriberExt, registry::LookupSpan,
    util::SubscriberInitExt,
};

const DEFAULT_LOG_DIRECTIVES: &str =
    "error,sottomano=warn,sottomano_panel_menus=warn,sottomano_panel_nodes=warn,\
     sottomano_top_start_zone=warn,sottomano_top_center_zone=warn,sottomano_top_end_zone=warn,\
     sottomano_bottom_start_zone=warn,sottomano_bottom_end_zone=warn,\
     sottomano_system_readings=warn,exwlshellev=warn,iced_exwlshell=warn,\
     sottomano_system_readings::desktop_notifications::sottomano_bus_objects::browser_page_reports=info";

const TRACE_FILE_VARIABLE: &str = "SOTTOMANO_TRACE_FILE";

const TRACE_FILTER_VARIABLE: &str = "SOTTOMANO_TRACE_FILTER";

const DEFAULT_TRACE_DIRECTIVES: &str =
    "error,sottomano=debug,sottomano_panel_menus=debug,sottomano_panel_nodes=debug,\
     sottomano_top_start_zone=debug,sottomano_top_center_zone=debug,sottomano_top_end_zone=debug,\
     sottomano_bottom_start_zone=debug,sottomano_bottom_end_zone=debug,\
     sottomano_system_readings=debug";

fn log_output_layer<Subscriber>() -> impl Layer<Subscriber>
where
    Subscriber: tracing::Subscriber + for<'span> LookupSpan<'span>,
{
    let environment_directives = match env::var(EnvFilter::DEFAULT_ENV) {
        Ok(directives) => directives,
        Err(VarError::NotPresent) => String::new(),
        Err(VarError::NotUnicode(raw_directives)) => panic!(
            "{} holds non-unicode log directives: {}",
            EnvFilter::DEFAULT_ENV,
            raw_directives.display()
        ),
    };
    fmt::layer()
        .with_span_events(FmtSpan::CLOSE)
        .with_filter(EnvFilter::new(format!(
            "{DEFAULT_LOG_DIRECTIVES},{environment_directives}"
        )))
}

fn install_tracing_subscriber() -> io::Result<()> {
    let (chrome_layer, trace_flush_guard) = env::var_os(TRACE_FILE_VARIABLE)
        .map(|trace_file_path| {
            ChromeLayerBuilder::new()
                .file(trace_file_path)
                .include_args(true)
                .build()
        })
        .unzip();
    let trace_directives =
        env::var(TRACE_FILTER_VARIABLE).unwrap_or_else(|_| DEFAULT_TRACE_DIRECTIVES.to_string());
    tracing_subscriber::registry()
        .with(log_output_layer())
        .with(chrome_layer.map(|layer| layer.with_filter(EnvFilter::new(trace_directives))))
        .init();
    process_diagnostics::process_load_report::spawn_load_reports(move || {
        trace_flush_guard.iter().for_each(FlushGuard::flush);
    })
}

pub(crate) const MIGRATION_FAILED_EXIT_CODE: u8 = 78;

#[derive(Debug, thiserror::Error)]
pub enum ShellFailure {
    #[error("{0}")]
    Command(#[from] command_line::CommandFailure),
    #[error("installing the tracing subscriber: {0}")]
    Tracing(#[from] io::Error),
    #[error("running the shell: {0}")]
    Shell(#[from] iced_exwlshell::Error),
}

pub fn run_shell() -> Result<ExitCode, ShellFailure> {
    let command_line = CommandLine::parse();
    if let Some(setup_command) = command_line.setup_command {
        setup_command.print(&sottomano_toml_config::config_home())?;
        return Ok(ExitCode::SUCCESS);
    }

    install_tracing_subscriber()?;
    if let Err(error) = migrate_state_store() {
        tracing::error!(error = %error, "could not migrate the state store");
        return Ok(ExitCode::from(MIGRATION_FAILED_EXIT_CODE));
    }

    let config_home = sottomano_toml_config::config_home();
    let config_file = ConfigFile::in_config_home(&config_home);
    let loaded = tracing::debug_span!("load config").in_scope(|| config_file.load());
    let config = loaded
        .as_ref()
        .map_or_else(|_| Config::default(), Config::clone);
    let secrets = SecretPaths::discover(&config.secrets, &config_home);
    let loaded = loaded.map(Box::new).map_err(Arc::new);

    let wayland = match wayland_client::Connection::connect_to_env() {
        Ok(connection) => WaylandLink::Connected(connection),
        Err(connection_error) => {
            tracing::error!(error = %connection_error, "wayland: no connection, outputs will not be tracked");
            WaylandLink::Unconnected
        }
    };
    let wl_settings = ExWlSettings {
        layer_settings: LayerShellSettings {
            start_mode: StartMode::Background,
            ..Default::default()
        },
        with_connection: match &wayland {
            WaylandLink::Connected(connection) => Some(connection.clone().into()),
            WaylandLink::Unconnected => None,
        },
        gestures: true,
        ..Default::default()
    };
    let default_font = resolved_font_faces(&config.theme.font).regular;
    let font_data = config.theme.font.data.to_vec();

    let shell_launch = DesktopShellLaunch {
        wayland,
        wl_settings,
        config,
        config_file,
        secrets,
        config_home,
        loaded,
        default_font,
        font_data,
    };
    match consumed_running_compositor(shell_launch) {
        Ok(shell_run) => {
            shell_run?;
            Ok(ExitCode::SUCCESS)
        }
        Err(missing_compositor) => {
            tracing::error!(reason = %missing_compositor, "no compositor session to run the shell in");
            Ok(ExitCode::FAILURE)
        }
    }
}
