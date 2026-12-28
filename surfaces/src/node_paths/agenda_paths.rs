use serde::{Deserialize, Serialize};

use super::{IndicatorPath, PlacedChild};
use crate::{
    indicator_keys::{
        caldav_indicators::CaldavIndicatorKey, child_identity::ChildIdentity,
        clock_indicators::ClockIndicatorKey, focus_indicators::FocusIndicatorKey,
        location_indicators::LocationIndicatorKey,
        notification_indicators::NotificationIndicatorKey,
        quiet_schedule_indicators::QuietScheduleIndicatorKey,
        weather_indicators::WeatherIndicatorKey,
    },
    menu_handles::menu_group_keys::AgendaGroupKey,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AgendaIndicatorPath {
    Clock(ClockIndicatorKey),
    Caldav(CaldavIndicatorKey),
    Weather(WeatherIndicatorKey),
    Location(LocationIndicatorKey),
    QuietSchedule(QuietScheduleIndicatorKey),
    Notification(NotificationIndicatorKey),
    SessionFocus(FocusIndicatorKey),
}

impl From<&AgendaIndicatorPath> for AgendaGroupKey {
    fn from(path: &AgendaIndicatorPath) -> Self {
        match path {
            AgendaIndicatorPath::Clock(_) => AgendaGroupKey::Clock,
            AgendaIndicatorPath::Caldav(_) => AgendaGroupKey::Caldav,
            AgendaIndicatorPath::Weather(_) => AgendaGroupKey::Weather,
            AgendaIndicatorPath::Location(_) => AgendaGroupKey::Location,
            AgendaIndicatorPath::QuietSchedule(_) => AgendaGroupKey::QuietSchedule,
            AgendaIndicatorPath::Notification(_) => AgendaGroupKey::Notification,
            AgendaIndicatorPath::SessionFocus(_) => AgendaGroupKey::SessionFocus,
        }
    }
}

impl<'path> From<&'path AgendaIndicatorPath> for &'path dyn ChildIdentity {
    fn from(path: &'path AgendaIndicatorPath) -> Self {
        match path {
            AgendaIndicatorPath::Clock(child) => child,
            AgendaIndicatorPath::Caldav(child) => child,
            AgendaIndicatorPath::Weather(child) => child,
            AgendaIndicatorPath::Location(child) => child,
            AgendaIndicatorPath::QuietSchedule(child) => child,
            AgendaIndicatorPath::Notification(child) => child,
            AgendaIndicatorPath::SessionFocus(child) => child,
        }
    }
}

impl From<PlacedChild<AgendaGroupKey, ClockIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<AgendaGroupKey, ClockIndicatorKey>) -> Self {
        IndicatorPath::Agenda(AgendaIndicatorPath::Clock(placed.child))
    }
}

impl From<PlacedChild<AgendaGroupKey, CaldavIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<AgendaGroupKey, CaldavIndicatorKey>) -> Self {
        IndicatorPath::Agenda(AgendaIndicatorPath::Caldav(placed.child))
    }
}

impl From<PlacedChild<AgendaGroupKey, WeatherIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<AgendaGroupKey, WeatherIndicatorKey>) -> Self {
        IndicatorPath::Agenda(AgendaIndicatorPath::Weather(placed.child))
    }
}

impl From<PlacedChild<AgendaGroupKey, LocationIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<AgendaGroupKey, LocationIndicatorKey>) -> Self {
        IndicatorPath::Agenda(AgendaIndicatorPath::Location(placed.child))
    }
}

impl From<PlacedChild<AgendaGroupKey, QuietScheduleIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<AgendaGroupKey, QuietScheduleIndicatorKey>) -> Self {
        IndicatorPath::Agenda(AgendaIndicatorPath::QuietSchedule(placed.child))
    }
}

impl From<PlacedChild<AgendaGroupKey, NotificationIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<AgendaGroupKey, NotificationIndicatorKey>) -> Self {
        IndicatorPath::Agenda(AgendaIndicatorPath::Notification(placed.child))
    }
}

impl From<PlacedChild<AgendaGroupKey, FocusIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<AgendaGroupKey, FocusIndicatorKey>) -> Self {
        IndicatorPath::Agenda(AgendaIndicatorPath::SessionFocus(placed.child))
    }
}
