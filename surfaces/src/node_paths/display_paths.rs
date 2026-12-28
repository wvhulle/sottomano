use serde::{Deserialize, Serialize};

use super::{IndicatorPath, PlacedChild};
use crate::{
    indicator_keys::{
        child_identity::ChildIdentity, color_temperature_indicators::ColorTemperatureIndicatorKey,
        dark_mode_indicators::DarkModeIndicatorKey, monitor_indicators::MonitorIndicatorKey,
        wallpaper_indicators::WallpaperIndicatorKey,
    },
    menu_handles::menu_group_keys::DisplayGroupKey,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DisplayIndicatorPath {
    Monitor(MonitorIndicatorKey),
    DarkMode(DarkModeIndicatorKey),
    ColorTemperature(ColorTemperatureIndicatorKey),
    Wallpaper(WallpaperIndicatorKey),
}

impl From<&DisplayIndicatorPath> for DisplayGroupKey {
    fn from(path: &DisplayIndicatorPath) -> Self {
        match path {
            DisplayIndicatorPath::Monitor(_) => DisplayGroupKey::Monitor,
            DisplayIndicatorPath::DarkMode(_) => DisplayGroupKey::DarkMode,
            DisplayIndicatorPath::ColorTemperature(_) => DisplayGroupKey::ColorTemperature,
            DisplayIndicatorPath::Wallpaper(_) => DisplayGroupKey::Wallpaper,
        }
    }
}

impl<'path> From<&'path DisplayIndicatorPath> for &'path dyn ChildIdentity {
    fn from(path: &'path DisplayIndicatorPath) -> Self {
        match path {
            DisplayIndicatorPath::Monitor(child) => child,
            DisplayIndicatorPath::DarkMode(child) => child,
            DisplayIndicatorPath::ColorTemperature(child) => child,
            DisplayIndicatorPath::Wallpaper(child) => child,
        }
    }
}

impl From<PlacedChild<DisplayGroupKey, MonitorIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<DisplayGroupKey, MonitorIndicatorKey>) -> Self {
        IndicatorPath::Display(DisplayIndicatorPath::Monitor(placed.child))
    }
}

impl From<PlacedChild<DisplayGroupKey, DarkModeIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<DisplayGroupKey, DarkModeIndicatorKey>) -> Self {
        IndicatorPath::Display(DisplayIndicatorPath::DarkMode(placed.child))
    }
}

impl From<PlacedChild<DisplayGroupKey, ColorTemperatureIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<DisplayGroupKey, ColorTemperatureIndicatorKey>) -> Self {
        IndicatorPath::Display(DisplayIndicatorPath::ColorTemperature(placed.child))
    }
}

impl From<PlacedChild<DisplayGroupKey, WallpaperIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<DisplayGroupKey, WallpaperIndicatorKey>) -> Self {
        IndicatorPath::Display(DisplayIndicatorPath::Wallpaper(placed.child))
    }
}
