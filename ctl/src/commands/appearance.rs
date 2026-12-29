use clap::{Args, Subcommand, ValueEnum};
use sottomano_bus_contract::{
    bus_contract::{COLOR_SCHEME_SWITCH_PATH, ControlCallRefusal},
    color_scheme_switch::{
        AutoSwitchState, ColorScheme, ColorSchemeReading, ColorSchemeSwitch1Proxy,
        UNSCHEDULED_SWITCH,
    },
    session_bus_reach::panel_delivery,
};
use zbus::{Connection, proxy::CacheProperties};

use crate::commands::status_follow::{RenderedStatus, StatusFlags, StatusFormat, local_time};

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
    scheme: ColorSchemeReading,
    auto_switch: AutoSwitchState,
    next_switch_at_unix_seconds: i64,
}

impl PrintedAppearance {
    async fn read(color_scheme_switch: &ColorSchemeSwitch1Proxy<'_>) -> zbus::Result<Self> {
        Ok(Self {
            scheme: color_scheme_switch.scheme().await?,
            auto_switch: color_scheme_switch.auto_switch().await?,
            next_switch_at_unix_seconds: color_scheme_switch.next_switch_at_unix_seconds().await?,
        })
    }
}

impl RenderedStatus for PrintedAppearance {
    fn rendered(&self, format: StatusFormat) -> String {
        let next_switch = local_time(self.next_switch_at_unix_seconds, UNSCHEDULED_SWITCH);
        let scheme = match self.scheme {
            ColorSchemeReading::Unread => None,
            ColorSchemeReading::Dark | ColorSchemeReading::Light => Some(self.scheme.to_string()),
        };
        if format == StatusFormat::Json {
            return serde_json::json!({
                "scheme": scheme,
                "auto_switch": self.auto_switch.to_string(),
                "next_switch_at": next_switch.map(|switch_at| switch_at.timestamp().to_string()),
            })
            .to_string();
        }
        let scheme = scheme.unwrap_or_else(|| "unknown".to_owned());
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
    pub async fn send(self, connection: &Connection) -> Result<(), ControlCallRefusal> {
        let color_scheme_switch = ColorSchemeSwitch1Proxy::builder(connection)
            .cache_properties(CacheProperties::No)
            .build()
            .await?;
        match self.action {
            AppearanceAction::Dark => {
                panel_delivery(color_scheme_switch.set_scheme(ColorScheme::Dark).await)?;
            }
            AppearanceAction::Light => {
                panel_delivery(color_scheme_switch.set_scheme(ColorScheme::Light).await)?;
            }
            AppearanceAction::Toggle => {
                panel_delivery(color_scheme_switch.toggle_scheme().await)?;
            }
            AppearanceAction::Auto { state } => {
                let wanted = match state {
                    AutoSwitchChoice::On => AutoSwitchState::On,
                    AutoSwitchChoice::Off => AutoSwitchState::Off,
                };
                panel_delivery(color_scheme_switch.set_auto_switch(wanted).await)?;
            }
            AppearanceAction::Status(status_flags) => {
                let destination = color_scheme_switch.inner().destination().to_owned();
                status_flags
                    .print(connection, destination, COLOR_SCHEME_SWITCH_PATH, || {
                        PrintedAppearance::read(&color_scheme_switch)
                    })
                    .await?;
            }
        }
        Ok(())
    }
}
