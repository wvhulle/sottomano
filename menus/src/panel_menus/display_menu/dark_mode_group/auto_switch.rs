use chrono::{DateTime, Utc};
use situo_client::GeoCoordinates;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{localized_durations::duration_text, localized_time::LocalizedTimeFormat},
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::{
    ColorMode, ModeSwitch, SolarSwitchSchedule, SunEventOffsets, SunOutlook,
};
use sottomano_toml_config::Config;

use super::{DarkModeGroup, DarkModeInteraction, DarkModeSource};
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Press, Refresh},
    },
    panel_menus::display_menu::dark_mode_group::{
        DarkModeMessage,
        sqlite_dark_mode_schedule::{AutoSwitchArming, DarkModeSchedule},
    },
};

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

impl AutoSwitchToggle {
    pub fn new(clock: Clock) -> Self {
        Self {
            saved_schedule: DarkModeSchedule::default(),
            observer: Observer::AwaitingLocationFix,
            last_switch_check: clock.utc(),
        }
    }

    pub fn schedule_hover_card(&self, clock: Clock) -> Vec<Section> {
        let upcoming = match self.status_at(clock.utc()) {
            ScheduleStatus::Disarmed => return vec![],
            ScheduleStatus::AwaitingLocationFix => {
                return vec![Section::new(
                    "Next switch",
                    dictionary_table([LabeledValue::new("Next", "waiting for a location fix")]),
                )];
            }
            ScheduleStatus::NoSunEvents => {
                return vec![Section::new(
                    "Next switch",
                    dictionary_table([LabeledValue::new("Next", "no sunrise or sunset soon")]),
                )];
            }
            ScheduleStatus::Following { upcoming, .. } => upcoming,
        };
        let offset = self
            .saved_schedule
            .sun_event_offsets
            .offset_for_mode(upcoming.target_mode);
        vec![Section::new(
            "Next switch",
            dictionary_table([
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
            ]),
        )]
    }

    pub fn press_does(&self) -> &'static str {
        match self.saved_schedule.auto_switch_arming {
            AutoSwitchArming::Armed => {
                "stop switching between light and dark at sunrise and sunset"
            }
            AutoSwitchArming::Disarmed => "switch to light at sunrise and to dark at sunset",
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

pub struct AutoSwitch<'model> {
    pub dark_mode: &'model DarkModeGroup,
}

impl<'model> PanelNode<'model> for AutoSwitch<'model> {
    type Message = DarkModeMessage;
    type Interaction = DarkModeInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Dark mode auto-switch")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Clock(Weight::Regular).into())
    }

    fn status(&self) -> StatusLook {
        StatusLook::from(
            self.dark_mode
                .auto_switch_toggle
                .saved_schedule
                .auto_switch_arming,
        )
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        self.dark_mode.auto_switch_toggle.schedule_hover_card(clock)
    }
}

impl<'model> Indicator<'model> for AutoSwitch<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        config: &'model Config,
        clock: Clock,
    ) -> IndicatorReadout {
        let now = clock.utc();
        IndicatorReadout {
            label: match self.dark_mode.auto_switch_toggle.status_at(now) {
                ScheduleStatus::Following { upcoming, .. } => ReadoutLabel::Labeled(duration_text(
                    upcoming.switch_time - now,
                    config.calendar.locale,
                )),
                ScheduleStatus::Disarmed
                | ScheduleStatus::AwaitingLocationFix
                | ScheduleStatus::NoSunEvents => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }

    fn pressed(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, DarkModeInteraction> {
        let auto_switch = &self.dark_mode.auto_switch_toggle;
        match gesture {
            MouseGesture::LeftClick => Press::Switches {
                position: auto_switch.saved_schedule.auto_switch_arming.into(),
                does: auto_switch.press_does(),
                interaction: DarkModeInteraction::ToggleAutoSwitch,
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<DarkModeMessage, DarkModeInteraction> {
        Refresh::Interaction(DarkModeInteraction::Refresh(DarkModeSource::Location))
    }
}
