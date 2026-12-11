use clap::{Args, Subcommand, ValueEnum};
use sottomano_ctl::{
    appearance_control::{AppearanceControlProxy, AutoSwitchState, ColorScheme},
    bus_contract::APPEARANCE_OBJECT_PATH,
};
use zbus::{Connection, proxy::CacheProperties};

use crate::{
    commands::status_follow::{RenderedStatus, StatusFlags, StatusFormat, local_time},
    session_bus_reach::panel_delivery,
};

#[derive(Debug, Args)]
pub struct AppearanceArguments {
    #[command(subcommand)]
    action: AppearanceAction,
}

#[derive(Debug, Subcommand)]
enum AppearanceAction {
    #[command(
        about = "Switch to the dark color scheme; with auto-switch on it holds until the next \
                 sunrise or sunset."
    )]
    Dark,
    #[command(
        about = "Switch to the light color scheme; with auto-switch on it holds until the next \
                 sunrise or sunset."
    )]
    Light,
    #[command(about = "Switch to the other color scheme.")]
    Toggle,
    #[command(
        about = "Turn switching at sunrise and sunset on or off; on applies the scheme for the \
                 current time of day at once."
    )]
    Auto {
        #[arg(value_enum)]
        state: AutoSwitchChoice,
    },
    #[command(
        about = "Print the color scheme, whether it auto-switches and when it switches next."
    )]
    Status(StatusFlags),
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum AutoSwitchChoice {
    On,
    Off,
}

struct PrintedAppearance {
    scheme: String,
    auto_switch: String,
    next_switch_at: String,
}

impl PrintedAppearance {
    async fn read(appearance_control: &AppearanceControlProxy<'_>) -> zbus::Result<Self> {
        Ok(Self {
            scheme: appearance_control.scheme().await?,
            auto_switch: appearance_control.auto_switch().await?,
            next_switch_at: appearance_control.next_switch_at().await?,
        })
    }
}

impl RenderedStatus for PrintedAppearance {
    fn rendered(&self, format: StatusFormat) -> String {
        let next_switch = local_time(&self.next_switch_at);
        if format == StatusFormat::Json {
            return serde_json::json!({
                "scheme": (!self.scheme.is_empty()).then_some(&self.scheme),
                "auto_switch": self.auto_switch,
                "next_switch_at": next_switch.map(|switch_at| switch_at.timestamp().to_string()),
            })
            .to_string();
        }
        let scheme = if self.scheme.is_empty() {
            "unknown"
        } else {
            self.scheme.as_str()
        };
        match next_switch {
            Some(switch_at) => format!(
                "{scheme} (auto-switch {}) switches {}",
                self.auto_switch,
                switch_at.strftime("%a %H:%M")
            ),
            None => format!("{scheme} (auto-switch {})", self.auto_switch),
        }
    }
}

impl AppearanceArguments {
    pub async fn send(self, connection: &Connection) -> zbus::Result<()> {
        let appearance_control = AppearanceControlProxy::builder(connection)
            .cache_properties(CacheProperties::No)
            .build()
            .await?;
        match self.action {
            AppearanceAction::Dark => {
                panel_delivery(appearance_control.set_scheme(ColorScheme::Dark).await)?;
            }
            AppearanceAction::Light => {
                panel_delivery(appearance_control.set_scheme(ColorScheme::Light).await)?;
            }
            AppearanceAction::Toggle => {
                panel_delivery(appearance_control.toggle_scheme().await)?;
            }
            AppearanceAction::Auto { state } => {
                let wanted = match state {
                    AutoSwitchChoice::On => AutoSwitchState::On,
                    AutoSwitchChoice::Off => AutoSwitchState::Off,
                };
                panel_delivery(appearance_control.set_auto_switch(wanted).await)?;
            }
            AppearanceAction::Status(status_flags) => {
                let destination = appearance_control.inner().destination().to_owned();
                status_flags
                    .print(connection, destination, APPEARANCE_OBJECT_PATH, || {
                        PrintedAppearance::read(&appearance_control)
                    })
                    .await?;
            }
        }
        Ok(())
    }
}
