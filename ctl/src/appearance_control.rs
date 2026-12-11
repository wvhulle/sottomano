use serde::{Deserialize, Serialize};
use zbus::zvariant::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[zvariant(signature = "s")]
#[serde(rename_all = "kebab-case")]
pub enum ColorScheme {
    Dark,
    Light,
}

impl ColorScheme {
    #[must_use]
    pub const fn wire_name(self) -> &'static str {
        match self {
            ColorScheme::Dark => "dark",
            ColorScheme::Light => "light",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[zvariant(signature = "s")]
#[serde(rename_all = "kebab-case")]
pub enum AutoSwitchState {
    On,
    Off,
}

impl AutoSwitchState {
    #[must_use]
    pub const fn wire_name(self) -> &'static str {
        match self {
            AutoSwitchState::On => "on",
            AutoSwitchState::Off => "off",
        }
    }
}

#[zbus::proxy(
    interface = "work.sottomano.Appearance1",
    default_service = "work.sottomano",
    default_path = "/work/sottomano/Appearance1"
)]
pub trait AppearanceControl {
    fn set_scheme(&self, scheme: ColorScheme) -> zbus::Result<()>;

    fn toggle_scheme(&self) -> zbus::Result<()>;

    fn set_auto_switch(&self, state: AutoSwitchState) -> zbus::Result<()>;

    #[zbus(property)]
    fn scheme(&self) -> zbus::Result<String>;

    #[zbus(property)]
    fn auto_switch(&self) -> zbus::Result<String>;

    #[zbus(property)]
    fn next_switch_at(&self) -> zbus::Result<String>;
}
