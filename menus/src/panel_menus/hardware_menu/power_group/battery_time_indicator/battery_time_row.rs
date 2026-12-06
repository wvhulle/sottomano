use chrono::Locale;
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
    notification_toasts::ongoing_toast::OngoingToastActionButton,
};
use sottomano_toml_config::{event_sounds::PowerSounds, severity::Severity};

use super::BatteryTime;
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_alert::IndicatorAlert,
        indicator_group_content::GroupEvent,
        panel_node::{Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::hardware_menu::power_group::{
        PowerGroup, PowerGroupNode, PowerInteraction, battery_refresh,
        power_profile_row::power_profile_control::PowerProfileInteraction,
    },
};

impl PowerGroup {
    pub(in crate::panel_menus::hardware_menu::power_group) fn battery_time_rows(
        &self,
        locale: Locale,
        sounds: &PowerSounds,
    ) -> Vec<GroupIndicator<'_>> {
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
            .collect()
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

pub struct BatteryTimeRow<'model> {
    pub group: PowerGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for BatteryTimeRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
