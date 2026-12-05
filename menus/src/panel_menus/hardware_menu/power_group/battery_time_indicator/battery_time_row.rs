use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
    notification_toasts::ongoing_toast::OngoingToastActionButton,
};
use sottomano_toml_config::{event_sounds::PowerSounds, severity::Severity};

use super::BatteryTime;
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_group_content::{IndicatorGroupExpansionMessage, IndicatorListing},
        panel_node::NodeAlerts,
    },
    panel_menus::hardware_menu::power_group::{
        PowerGroup, PowerInteraction, battery_refresh,
        power_profile_indicator::power_profile_control::PowerProfileInteraction,
    },
};

impl PowerGroup {
    pub(in crate::panel_menus::hardware_menu::power_group) fn battery_time_listing(
        &self,
        locale: Locale,
        sounds: &PowerSounds,
    ) -> IndicatorListing<'_> {
        IndicatorListing::Listed(
            self.battery_time()
                .map(|time| {
                    time.indicator(locale, sounds)
                        .with_alert(self.battery_time_alert(time, locale, sounds))
                        .with_hover_card(Box::new(move |_| {
                            self.battery.hover_card_with(time.hover_card())
                        }))
                        .refreshed_by(battery_refresh())
                })
                .into_iter()
                .collect(),
        )
    }

    fn battery_time_alert(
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
                    PowerInteraction::Expansion(IndicatorGroupExpansionMessage::Expand),
                    locale,
                    clock,
                )
            })
            .into_iter()
            .collect()
    }

    fn battery_time(&self) -> Option<BatteryTime> {
        self.time_indicator
            .time_for(self.battery.get()?, self.power_profile.active_estimate())
    }
}
