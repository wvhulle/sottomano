use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode, Presence, ToastingState,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::NodeName,
    notification_toasts::ongoing_toast::ToastActionButton,
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    battery_power_profiles::{power_profiles_daemon::Profile, upower_battery_state::BatterySource},
    desktop_notifications::notification_data::ActionButtonTone,
};
use sottomano_toml_config::Config;

use super::{BatteryTime, BatteryTimeIndicator, TIME_LEFT_INDICATOR_NAME};
use crate::hardware_menu::power_group::{
    PowerRowFromParent,
    estimate_columns::{Forecast, Unforecastable},
    power_profile::power_profile_control::PowerProfileControl,
};

pub fn battery_time(
    battery: &LatestSourceValue<BatterySource>,
    charge_curve: &BatteryTimeIndicator,
    profile: &PowerProfileControl,
) -> Option<BatteryTime> {
    let drain = profile.active_estimate(battery).map_or(
        Forecast::Unavailable(Unforecastable::NoDrainHistory),
        Forecast::Estimated,
    );
    charge_curve.time_for(battery.get()?, drain)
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
    pub state: ToastingState,
}

impl BatteryTimeLeft {
    pub fn presence(
        battery: &LatestSourceValue<BatterySource>,
        charge_curve: &BatteryTimeIndicator,
        profile: &PowerProfileControl,
    ) -> Presence {
        match battery_time(battery, charge_curve, profile) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    pub fn time_alert(
        time: BatteryTime,
        profile: &PowerProfileControl,
        config: &Config,
    ) -> NodeAlert<BatteryTimeLeftMessage> {
        let switch_to_saving_profiles =
            profile
                .profiles_saving_more_power()
                .map(|saving_profile| ToastActionButton {
                    glyph: Phosphor::Leaf(Weight::Regular).into(),
                    button_label: saving_profile.title().to_owned(),
                    tone: ActionButtonTone::Affirmative,
                    on_button_pressed: BatteryTimeLeftMessage::SwitchToProfile(saving_profile),
                });
        time.alert(
            config.calendar.locale,
            &config.panel_menus.hardware.power,
            switch_to_saving_profiles.collect(),
        )
    }
}

impl PanelNode for BatteryTimeLeft {
    type Message = BatteryTimeLeftMessage;
    type FromParent<'parent> = PowerRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, BatteryTimeLeftMessage> {
        fn value_view<'node>(
            config: &'node Config,
            from_parent: PowerRowFromParent<'node>,
        ) -> Element<'node, BatteryTimeLeftMessage> {
            NodeValue::from(from_parent.battery)
                .unlisted_while_missing()
                .view(config, move |_battery| {
                    match battery_time(
                        from_parent.battery,
                        from_parent.charge_curve,
                        from_parent.profile,
                    ) {
                        Some(time) => panel_figures(
                            &config.theme.font,
                            time.label_text(config.calendar.locale),
                        )
                        .into(),
                        None => Space::new().into(),
                    }
                })
        }

        fn icon_view<'node>(
            config: &Config,
            from_parent: PowerRowFromParent<'_>,
            state: &IndicatorState,
            clock: Clock,
        ) -> Element<'node, BatteryTimeLeftMessage> {
            let look = match battery_time(
                from_parent.battery,
                from_parent.charge_curve,
                from_parent.profile,
            ) {
                Some(time) => {
                    time.status_look(config.panel_menus.hardware.power.time_left.converted())
                }
                None => StatusLook::default(),
            };
            let look = state.recovery.shown_look(look, clock);

            match battery_time(
                from_parent.battery,
                from_parent.charge_curve,
                from_parent.profile,
            ) {
                Some(time) => time.glyph(),
                None => IconGlyph::from(Phosphor::Hourglass(Weight::Regular)),
            }
            .view(config.theme.font.icon_size_px, look.glyph_color())
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| {
                        icon_view(config, from_parent, &self.state.indicator, clock)
                    })
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                PanelItem::new(icon_view(config, from_parent, &self.state.indicator, clock))
                    .value(value_view(config, from_parent))
                    .view(&self.state.indicator, parent_state, config)
            }
            DrawPlacement::Handle(_) => value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: BatteryTimeLeftMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<BatteryTimeLeftMessage> {
        match message {
            BatteryTimeLeftMessage::SwitchToProfile(_) => NodeAction::None,
            BatteryTimeLeftMessage::State(message) => self.state.update(message, parent_state),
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
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let profile = from_parent.profile;
        let sections = [from_parent.battery.section(|_| {
            match battery_time(from_parent.battery, from_parent.charge_curve, profile) {
                Some(time) => SectionBody::from(&time),
                None => SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Paragraph("no battery time estimate yet".into()),
                },
            }
        })];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
