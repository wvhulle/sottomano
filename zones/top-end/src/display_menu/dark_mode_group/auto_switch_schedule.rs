use chrono::{DateTime, Utc};
use situo_location_proxy::GeoCoordinates;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_time::LocalizedTimeFormat,
};
use sottomano_system_readings::{
    ShellSource,
    screen_brightness_color::solar_switch_schedule::{
        ColorMode, ModeSwitch, SolarSwitchSchedule, SunEventOffsets, SunOutlook,
    },
};
use sottomano_toml_config::Config;

use super::sqlite_dark_mode_schedule::{AutoSwitchArming, DarkModeSchedule};

pub struct AutoSwitchToggle {
    pub saved_schedule: DarkModeSchedule,
    observer: Observer,
    last_switch_check: DateTime<Utc>,
}

enum Observer {
    AwaitingLocationFix,
    Located(GeoCoordinates),
}

pub enum ScheduleStatus {
    Disarmed,
    AwaitingLocationFix,
    NoSunEvents,
    Following {
        latest: ModeSwitch,
        upcoming: ModeSwitch,
    },
}

pub enum SwitchDecision {
    Apply(ColorMode),
    Hold,
}

impl ShellSource for AutoSwitchToggle {}

impl AutoSwitchToggle {
    #[must_use]
    pub fn new(clock: Clock) -> Self {
        Self {
            saved_schedule: DarkModeSchedule::default(),
            observer: Observer::AwaitingLocationFix,
            last_switch_check: clock.utc(),
        }
    }

    pub fn update_location(&mut self, observer_location: GeoCoordinates) {
        self.observer = Observer::Located(observer_location);
    }

    pub fn toggle_auto_switch(&mut self) {
        self.saved_schedule.auto_switch_arming = self.saved_schedule.auto_switch_arming.toggled();
    }

    pub fn change_sun_event_offsets(&mut self, offsets: SunEventOffsets) {
        self.saved_schedule.sun_event_offsets = offsets;
    }

    pub fn mark_checked(&mut self, now: DateTime<Utc>) {
        self.last_switch_check = now;
    }

    #[must_use]
    pub fn status_at(&self, now: DateTime<Utc>) -> ScheduleStatus {
        let saved = self.saved_schedule;
        if saved.auto_switch_arming == AutoSwitchArming::Disarmed {
            return ScheduleStatus::Disarmed;
        }
        let Observer::Located(observer_location) = self.observer else {
            return ScheduleStatus::AwaitingLocationFix;
        };
        let schedule = SolarSwitchSchedule {
            observer_location,
            sun_event_offsets: saved.sun_event_offsets,
        };
        match schedule.outlook_at(now) {
            SunOutlook::NoSunEvents => ScheduleStatus::NoSunEvents,
            SunOutlook::Alternating { latest, upcoming } => {
                ScheduleStatus::Following { latest, upcoming }
            }
        }
    }

    #[must_use]
    pub fn switch_decision_at(&self, now: DateTime<Utc>) -> SwitchDecision {
        match self.status_at(now) {
            ScheduleStatus::Following { latest, .. }
                if self.last_switch_check < latest.switch_time =>
            {
                SwitchDecision::Apply(latest.target_mode)
            }
            ScheduleStatus::Following { .. }
            | ScheduleStatus::Disarmed
            | ScheduleStatus::AwaitingLocationFix
            | ScheduleStatus::NoSunEvents => SwitchDecision::Hold,
        }
    }
}

pub(super) fn next_switch_body(
    schedule: &AutoSwitchToggle,
    _config: &Config,
    clock: Clock,
) -> SectionBody {
    let upcoming = match schedule.status_at(clock.utc()) {
        ScheduleStatus::Disarmed => return SectionBody::from(dictionary_table([])),
        ScheduleStatus::AwaitingLocationFix => {
            return SectionBody::from(dictionary_table([LabeledValue::new(
                "Next",
                "waiting for a location fix",
            )]));
        }
        ScheduleStatus::NoSunEvents => {
            return SectionBody::from(dictionary_table([LabeledValue::new(
                "Next",
                "no sunrise or sunset soon",
            )]));
        }
        ScheduleStatus::Following { upcoming, .. } => upcoming,
    };
    let offset = schedule
        .saved_schedule
        .sun_event_offsets
        .offset_for_mode(upcoming.target_mode);
    SectionBody::from(dictionary_table([
        LabeledValue::new(
            upcoming.target_mode.sun_event_label().to_owned(),
            ValueCell::Time {
                at: upcoming.switch_time - offset,
                format: LocalizedTimeFormat::TimeOfDay,
            },
        ),
        LabeledValue::new("Offset".to_owned(), ValueCell::SignedDuration(offset)),
        LabeledValue::new(
            format!("Switch to {}", upcoming.target_mode.umbra_name()),
            ValueCell::Time {
                at: upcoming.switch_time,
                format: LocalizedTimeFormat::TimeOfDay,
            },
        ),
    ]))
}
