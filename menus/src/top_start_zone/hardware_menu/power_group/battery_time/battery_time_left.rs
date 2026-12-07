use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::NodeName,
    notification_toasts::ongoing_toast::OngoingToastActionButton,
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_text,
    },
};
use sottomano_system_readings::battery_power_profiles::power_profiles_daemon::Profile;
use sottomano_toml_config::{Config, severity::Severity};

use super::{BatteryTime, TIME_LEFT_INDICATOR_NAME};
use crate::{
    group_indicators::{
        indicator_alert::NodeAlert,
        node_tree::{
            CardedNode, IndicatorState, NodeAction, NodePlace, NodeStateMessage, NodeValue,
            PanelItem, PanelNode, Presence,
        },
    },
    top_start_zone::hardware_menu::power_group::{
        PowerReadings, PowerRowInput, power_profile::power_profile_control::PowerProfileControl,
    },
};

pub fn battery_time(
    readings: &PowerReadings,
    profile: &PowerProfileControl,
) -> Option<BatteryTime> {
    readings
        .charge_curve
        .time_for(readings.battery.get()?, profile.active_estimate())
}

#[derive(Debug, Clone)]
pub enum BatteryTimeLeftMessage {
    SwitchToProfile(Profile),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for BatteryTimeLeftMessage {
    fn from(message: NodeStateMessage) -> Self {
        BatteryTimeLeftMessage::State(message)
    }
}

pub struct BatteryTimeLeft {
    pub state: IndicatorState,
}

impl BatteryTimeLeft {
    pub fn presence(&self, readings: &PowerReadings, profile: &PowerProfileControl) -> Presence {
        match battery_time(readings, profile) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    pub fn time_alert(
        &self,
        time: BatteryTime,
        profile: &PowerProfileControl,
        config: &Config,
    ) -> NodeAlert<BatteryTimeLeftMessage> {
        let switch_to_saving_profiles =
            profile
                .profiles_saving_more_power()
                .map(|saving_profile| OngoingToastActionButton {
                    button_label: saving_profile.title().to_owned(),
                    severity: Severity::Good,
                    on_button_pressed: BatteryTimeLeftMessage::SwitchToProfile(saving_profile),
                });
        time.alert(
            config.calendar.locale,
            &config.panel_menus.hardware.power.sounds,
        )
        .with_action_buttons(switch_to_saving_profiles)
    }
}

impl PanelNode for BatteryTimeLeft {
    type Message = BatteryTimeLeftMessage;
    type Input<'input> = PowerRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PowerRowInput<'node>,
    ) -> Element<'node, BatteryTimeLeftMessage> {
        fn value_view<'node>(
            config: &'node Config,
            input: PowerRowInput<'node>,
        ) -> Element<'node, BatteryTimeLeftMessage> {
            NodeValue::from(&input.readings.battery)
                .unlisted_while_missing()
                .view(config, move |_battery| {
                    match battery_time(input.readings, input.profile) {
                        Some(time) => {
                            panel_text(&config.theme.font, time.label_text(config.calendar.locale))
                                .into()
                        }
                        None => Space::new().into(),
                    }
                })
        }

        fn icon_view<'node>(
            config: &Config,
            input: PowerRowInput<'_>,
        ) -> Element<'node, BatteryTimeLeftMessage> {
            let look = match battery_time(input.readings, input.profile) {
                Some(time) => time.status_look(),
                None => StatusLook::default(),
            };

            match battery_time(input.readings, input.profile) {
                Some(time) => time.glyph(),
                None => IconGlyph::from(Phosphor::Hourglass(Weight::Regular)),
            }
            .view(config.theme.font.icon_size_px, look.glyph_color())
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, input))
                    .value(value_view(config, input))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config, input))
                .value(value_view(config, input))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input),
        }
    }

    fn update(
        &mut self,
        message: BatteryTimeLeftMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<BatteryTimeLeftMessage> {
        match message {
            BatteryTimeLeftMessage::SwitchToProfile(_) => NodeAction::None,
            BatteryTimeLeftMessage::State(message) => self.state.update(message),
        }
    }
}

impl CardedNode for BatteryTimeLeft {
    fn name(&self) -> NodeName {
        NodeName::fixed(TIME_LEFT_INDICATOR_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::Input<'node>,
    ) -> HoverCard {
        let readings = input.readings;
        let profile = input.profile;
        let sections = {
            match battery_time(readings, profile) {
                Some(time) => readings.battery.hover_card_with(time.hover_card()),
                None => Vec::new(),
            }
        };
        self.gestures(config, input).hover_card(sections)
    }
}
