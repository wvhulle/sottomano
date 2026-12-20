use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use zbus::Type;

use crate::bus_contract::ControlCallRefusal;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[zbus(signature = "s")]
pub enum ColorScheme {
    Dark,
    Light,
}

impl Display for ColorScheme {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            ColorScheme::Dark => "dark",
            ColorScheme::Light => "light",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[zbus(signature = "s")]
pub enum ColorSchemeReading {
    Unread,
    Dark,
    Light,
}

impl Display for ColorSchemeReading {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            ColorSchemeReading::Unread => "unread",
            ColorSchemeReading::Dark => "dark",
            ColorSchemeReading::Light => "light",
        })
    }
}

impl From<ColorScheme> for ColorSchemeReading {
    fn from(scheme: ColorScheme) -> Self {
        match scheme {
            ColorScheme::Dark => ColorSchemeReading::Dark,
            ColorScheme::Light => ColorSchemeReading::Light,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[zbus(signature = "s")]
pub enum AutoSwitchState {
    On,
    Off,
}

impl Display for AutoSwitchState {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            AutoSwitchState::On => "on",
            AutoSwitchState::Off => "off",
        })
    }
}

pub const UNSCHEDULED_SWITCH: i64 = 0;

#[zbus::proxy(
    interface = "work.sottomano.ColorSchemeSwitch1",
    default_service = "work.sottomano",
    default_path = "/work/sottomano/ColorSchemeSwitch"
)]
pub trait ColorSchemeSwitch1 {
    fn set_scheme(&self, scheme: ColorScheme) -> Result<(), ControlCallRefusal>;

    fn toggle_scheme(&self) -> Result<(), ControlCallRefusal>;

    fn set_auto_switch(&self, state: AutoSwitchState) -> Result<(), ControlCallRefusal>;

    #[zbus(property)]
    fn scheme(&self) -> zbus::Result<ColorSchemeReading>;

    #[zbus(property)]
    fn auto_switch(&self) -> zbus::Result<AutoSwitchState>;

    #[zbus(property)]
    fn next_switch_at_unix_seconds(&self) -> zbus::Result<i64>;
}
