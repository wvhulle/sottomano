use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, NodeAction, NodeValue, Presence, SectionNode,
        panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{Caption, Section, SectionBody, SectionContent},
    notification_toasts::ongoing_toast::ToastActionButton,
    shell_theme::{status_look::StatusLook, themed_text::panel_figures},
};
use sottomano_system_readings::{
    Source, battery_power_profiles::upower_battery_state::BatterySource,
    desktop_notifications::notification_data::ActionButtonTone,
};
use sottomano_toml_config::Config;

use super::BatteryTime;
use crate::hardware_menu::power_group::{
    PowerGroup, PowerIndicatorMessage, PowerInput, PowerReadings,
    estimate_columns::{Forecast, Unforecastable},
    power_profile::power_profile_control::PowerProfileControl,
};

fn battery_time(readings: &PowerReadings) -> Option<BatteryTime> {
    let drain = readings.profile.active_estimate(&readings.battery).map_or(
        Forecast::Unavailable(Unforecastable::NoDrainHistory),
        Forecast::Estimated,
    );
    readings
        .charge_curve
        .time_for(readings.battery.get()?, drain)
}

fn time_alert(
    time: BatteryTime,
    profile: &PowerProfileControl,
    config: &Config,
) -> NodeAlert<ChildEvent<PowerIndicatorMessage>> {
    let switch_to_saving_profiles =
        profile
            .profiles_saving_more_power()
            .map(|saving_profile| ToastActionButton {
                glyph: Phosphor::Leaf(Weight::Regular).into(),
                button_label: saving_profile.title().to_owned(),
                tone: ActionButtonTone::Affirmative,
                on_button_pressed: ChildEvent::Node(PowerIndicatorMessage::SwitchToProfile(
                    saving_profile,
                )),
            });
    time.alert(
        config.calendar.locale,
        &config.panel_menus.hardware.power,
        switch_to_saving_profiles.collect(),
    )
}

pub struct BatteryTimeLeft {
    pub state: ChildState,
    pub sections: BTreeMap<BatteryTimeLeftSection, SectionNode<BatteryTimeLeft>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BatteryTimeLeftSection {
    Forecast,
}

impl Default for BatteryTimeLeft {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                BatteryTimeLeftSection::Forecast,
                SectionNode::<BatteryTimeLeft>::listed(BatterySource::NAME, forecast_section),
            )]),
        }
    }
}

fn forecast_section(
    _node: &BatteryTimeLeft,
    input: PowerInput<'_>,
    _config: &Config,
    _clock: Clock,
) -> Section {
    input
        .readings
        .battery
        .section(|_battery| match battery_time(input.readings) {
            Some(time) => SectionBody::from(&time),
            None => SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("no battery time estimate yet".into()),
            },
        })
}

impl Display for BatteryTimeLeft {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Time left")
    }
}

impl Index<BatteryTimeLeftSection> for BatteryTimeLeft {
    type Output = SectionNode<BatteryTimeLeft>;

    fn index(&self, section: BatteryTimeLeftSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for BatteryTimeLeft {
    type ChildKey = BatteryTimeLeftSection;
    type Child = SectionNode<BatteryTimeLeft>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = PowerInput<'parent>;
    type Message = PowerIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = BatteryTimeLeftSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<PowerGroup> for BatteryTimeLeft {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: PowerInput<'_>, _clock: Clock) -> Presence {
        match battery_time(input.readings) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Hourglass(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: PowerInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, PowerIndicatorMessage> {
        let (glyph, look) = match battery_time(input.readings) {
            Some(time) => (
                time.glyph(),
                time.status_look(config.panel_menus.hardware.power.time_left.converted()),
            ),
            None => (self.node_glyph(), StatusLook::default()),
        };
        let look = self.state.indicator().recovery.shown_look(look, clock);
        glyph.view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value<'node>(
        &'node self,
        input: PowerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, PowerIndicatorMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(&input.readings.battery)
                .unlisted_while_missing()
                .view(config, |_battery| match battery_time(input.readings) {
                    Some(time) => {
                        panel_figures(&config.theme.font, time.label_text(config.calendar.locale))
                            .into()
                    }
                    None => Space::new().into(),
                }),
        )
    }

    fn reading_changed(
        &mut self,
        input: PowerInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<PowerIndicatorMessage>> {
        match battery_time(input.readings) {
            Some(time) => self.state.raised(
                time_alert(time, &input.readings.profile, config),
                self.to_string(),
                config,
                clock,
                input.group_state,
            ),
            None => NodeAction::None,
        }
    }
}
