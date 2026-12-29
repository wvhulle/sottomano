use chrono::Local;
use sottomano_bus_contract::color_scheme_switch::{AutoSwitchState, ColorScheme};
use sottomano_panel_nodes::group_indicators::node_tree::NodeAction;
use sottomano_surfaces::background_runtime::{background_work::logged_failure_task, clock::Clock};
use sottomano_system_readings::{
    desktop_notifications::appearance_requests::{
        AppearanceRequest, AppearanceStatus, NextSchemeSwitch, SchemeReading,
    },
    screen_brightness_color::solar_switch_schedule::ColorMode,
};

use super::{
    DarkModeMessage, ScheduleStatus,
    dark_mode_control::DarkModeControl,
    sqlite_dark_mode_schedule::{self, AutoSwitchArming},
};

fn requested_mode(scheme: ColorScheme) -> ColorMode {
    match scheme {
        ColorScheme::Dark => ColorMode::Dark,
        ColorScheme::Light => ColorMode::Light,
    }
}

fn reported_scheme(mode: ColorMode) -> ColorScheme {
    match mode {
        ColorMode::Dark => ColorScheme::Dark,
        ColorMode::Light => ColorScheme::Light,
    }
}

impl DarkModeControl {
    pub(super) fn follow_appearance_request(
        &mut self,
        request: AppearanceRequest,
        clock: Clock,
    ) -> NodeAction<DarkModeMessage> {
        match request {
            AppearanceRequest::SetScheme(scheme) => {
                self.apply_color_mode(requested_mode(scheme)).into()
            }
            AppearanceRequest::ToggleScheme => {
                self.apply_color_mode(self.scheme().opposite_mode()).into()
            }
            AppearanceRequest::AutoSwitch(state) => self.arm_auto_switch(state, clock),
        }
    }

    fn arm_auto_switch(
        &mut self,
        state: AutoSwitchState,
        clock: Clock,
    ) -> NodeAction<DarkModeMessage> {
        let wanted_arming = match state {
            AutoSwitchState::On => AutoSwitchArming::Armed,
            AutoSwitchState::Off => AutoSwitchArming::Disarmed,
        };
        let schedule = &mut self.readings.auto_switch;
        if schedule.saved_schedule.auto_switch_arming == wanted_arming {
            return NodeAction::None;
        }
        schedule.toggle_auto_switch();
        let saved = logged_failure_task(
            "dark mode schedule: save".to_owned(),
            sqlite_dark_mode_schedule::save(schedule.saved_schedule),
        )
        .into();
        let ScheduleStatus::Following { latest, .. } = schedule.status_at(clock.utc()) else {
            return saved;
        };
        NodeAction::Batch(vec![
            saved,
            self.apply_color_mode(latest.target_mode).into(),
        ])
    }

    pub(super) fn appearance_status(&self, clock: Clock) -> AppearanceStatus {
        let schedule = &self.readings.auto_switch;
        AppearanceStatus {
            scheme: self
                .readings
                .color_mode
                .sample
                .get()
                .map_or(SchemeReading::Unread, |dark_mode| {
                    SchemeReading::Read(reported_scheme(dark_mode.color_mode))
                }),
            auto_switch: match schedule.saved_schedule.auto_switch_arming {
                AutoSwitchArming::Armed => AutoSwitchState::On,
                AutoSwitchArming::Disarmed => AutoSwitchState::Off,
            },
            next_switch: match schedule.status_at(clock.utc()) {
                ScheduleStatus::Following { upcoming, .. } => {
                    NextSchemeSwitch::At(upcoming.switch_time.with_timezone(&Local))
                }
                ScheduleStatus::Disarmed
                | ScheduleStatus::AwaitingLocationFix
                | ScheduleStatus::NoSunEvents => NextSchemeSwitch::Unscheduled,
            },
        }
    }
}
