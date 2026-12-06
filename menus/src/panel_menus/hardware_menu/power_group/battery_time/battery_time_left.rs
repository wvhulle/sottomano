use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::Section,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    notification_toasts::ongoing_toast::OngoingToastActionButton,
    shell_theme::status_look::StatusLook,
};
use sottomano_toml_config::{Config, event_sounds::PowerSounds, severity::Severity};

use super::{BatteryTime, TIME_LEFT_INDICATOR_NAME};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, NodeAlerts, PanelNode, Presence, Refresh},
    },
    panel_menus::hardware_menu::power_group::{
        Battery, PowerGroup, PowerInteraction, PowerMessage, battery_refresh,
        power_profile::power_profile_control::PowerProfileInteraction,
    },
};

impl PowerGroup {
    pub(in crate::panel_menus::hardware_menu::power_group) fn battery_time_alert(
        &self,
        time: BatteryTime,
        locale: Locale,
        sounds: &PowerSounds,
    ) -> IndicatorAlert {
        let switch_to_saving_profiles =
            self.power_profile
                .profiles_saving_more_power()
                .map(|profile| OngoingToastActionButton {
                    button_label: profile.title().to_owned(),
                    severity: Severity::Good,
                    on_button_pressed: PowerInteraction::PowerProfile(
                        PowerProfileInteraction::SwitchToProfile(profile),
                    ),
                });
        time.alert(locale, sounds)
            .with_action_buttons(switch_to_saving_profiles)
    }

    #[must_use]
    pub fn handle_alerts(&self, locale: Locale, sounds: &PowerSounds, clock: Clock) -> NodeAlerts {
        self.battery_time()
            .map(|time| {
                self.battery_time_alert(time, locale, sounds).node_alerts(
                    IndicatorGroupIdentity::sole(IndicatorGroupFamily::Power),
                    locale,
                    clock,
                )
            })
            .into_iter()
            .collect()
    }

    pub(in crate::panel_menus::hardware_menu::power_group) fn battery_time(
        &self,
    ) -> Option<BatteryTime> {
        self.time_indicator
            .time_for(self.battery.get()?, self.power_profile.active_estimate())
    }
}

pub struct BatteryTimeLeft<'model> {
    pub power: &'model PowerGroup,
}

impl<'model> PanelNode<'model> for BatteryTimeLeft<'model> {
    type Message = PowerMessage;
    type Interaction = PowerInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(TIME_LEFT_INDICATOR_NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(match self.power.battery_time() {
            Some(time) => time.glyph(),
            None => Phosphor::Hourglass(Weight::Regular).into(),
        })
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.power
            .battery_time()
            .map(|time| self.power.battery.hover_card_with(time.hover_card()))
            .unwrap_or_default()
    }
}

impl<'model> Indicator<'model> for BatteryTimeLeft<'model> {
    type Reading = Battery;

    fn reading(&self) -> Held<'model, Battery> {
        Held::from(&self.power.battery).unlisted_while_absent()
    }

    fn listed(&self, _battery: &'model Battery) -> Presence {
        match self.power.battery_time() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn readout(
        &self,
        _battery: &'model Battery,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match self.power.battery_time() {
                Some(time) => ReadoutLabel::Labeled(time.label_text(config.calendar.locale)),
                None => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        _battery: &'model Battery,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        match self.power.battery_time() {
            Some(time) => self.power.battery_time_alert(
                time,
                config.calendar.locale,
                &config.panel_menus.hardware.power.sounds,
            ),
            None => IndicatorAlert::new(TIME_LEFT_INDICATOR_NAME, StatusLook::default()),
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<PowerMessage, PowerInteraction> {
        Refresh::Interaction(battery_refresh())
    }
}
