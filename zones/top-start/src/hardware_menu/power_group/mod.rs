use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeOpening, NodeStateMessage,
    group_state_changed, panel_node::PanelNode, toasting_indicator,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::shown_hover_card::AlertWatch,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::power_indicators::PowerIndicatorKey,
    menu_handles::menu_group_keys::HardwareGroupKey,
};
use sottomano_system_readings::battery_power_profiles::{
    power_profiles_daemon::{ConditionsSource, ProfileStatusSource},
    upower_battery_state::BatterySource,
};
use sottomano_toml_config::Config;

use self::{
    battery_charge::BatteryCharge,
    battery_time::battery_time_left::BatteryTimeLeft,
    charger_connection::ChargerConnection,
    power_flow::PowerFlow,
    power_profile::{
        PowerProfile,
        power_profile_control::{ProfileControlMessage, commit_profile_switch},
    },
};
pub use self::{
    power_messages::{PowerIndicatorMessage, PowerMessage},
    power_readings::{PowerInput, PowerReadings},
};
use crate::hardware_menu::{HardwareInput, HardwareMenu};

mod battery_charge;
mod battery_delivery;
mod battery_time;
mod charger_connection;
mod charger_notices;
mod estimate_columns;
mod power_flow;
mod power_messages;
mod power_profile;
mod power_readings;
mod sample_spacing;

pub struct PowerGroup {
    pub readings: PowerReadings,
    pub indicators: BTreeMap<PowerIndicatorKey, Box<dyn IndicatorNode<PowerGroup>>>,
    pub state: GroupState,
}

impl Default for PowerGroup {
    fn default() -> Self {
        let state = GroupState::default();
        let indicators = {
            let indicators: [(PowerIndicatorKey, Box<dyn IndicatorNode<PowerGroup>>); 4] = [
                (
                    PowerIndicatorKey::PowerProfile,
                    toasting_indicator(AlertWatch::Watched, PowerProfile::default()),
                ),
                (
                    PowerIndicatorKey::BatteryCharge,
                    Box::new(BatteryCharge::default()),
                ),
                (PowerIndicatorKey::PowerFlow, Box::new(PowerFlow::default())),
                (
                    PowerIndicatorKey::BatteryTimeLeft,
                    toasting_indicator(AlertWatch::Watched, BatteryTimeLeft::default()),
                ),
            ];
            BTreeMap::from(indicators)
        };
        Self {
            readings: PowerReadings::default(),
            indicators,
            state,
        }
    }
}

impl Index<PowerIndicatorKey> for PowerGroup {
    type Output = dyn IndicatorNode<PowerGroup>;

    fn index(&self, key: PowerIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for PowerGroup {
    type ChildKey = PowerIndicatorKey;
    type Child = dyn IndicatorNode<PowerGroup>;
    type ChildMessage = PowerIndicatorMessage;
    type ChildInput<'parent> = PowerInput<'parent>;
    type Message = PowerMessage;

    fn child_keys(&self) -> impl Iterator<Item = PowerIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for PowerGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Power.title())
    }
}

impl PowerGroup {
    fn power_input(&self) -> PowerInput<'_> {
        PowerInput {
            readings: &self.readings,
            group_state: &self.state,
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, PowerMessage> {
        match self.readings.battery.get() {
            Some(battery) => ChargerConnection::from(battery).battery_glyph(battery.capacity),
            None => self.node_glyph(),
        }
        .view(config.theme.font.icon_size_px, text_color)
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
    ) -> HeadlineValue<'node, PowerMessage> {
        match self.readings.battery.get() {
            Some(_) => self[PowerIndicatorKey::BatteryCharge].headline_value(
                PowerIndicatorKey::BatteryCharge,
                self.power_input(),
                config,
                clock,
            ),
            None => HeadlineValue::Shown(Space::new().into()),
        }
    }

    fn reading_changed(
        &mut self,
        group_key: &HardwareGroupKey,
        key: PowerIndicatorKey,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PowerMessage> {
        let input = PowerInput {
            readings: &self.readings,
            group_state: &self.state,
        };
        Self::readings_changed(
            &mut self.indicators,
            |changed_key| *changed_key == key,
            input,
            group_key,
            config,
            clock,
        )
    }

    fn state_changed(
        &mut self,
        group_key: &HardwareGroupKey,
        message: NodeStateMessage,
    ) -> NodeAction<PowerMessage> {
        self.readings.system_bus.adopt(&message);
        let changed =
            group_state_changed(&mut self.indicators, message, group_key, &mut self.state);
        let profile_opening = self[PowerIndicatorKey::PowerProfile]
            .state()
            .indicator()
            .opening(&self.state);
        if profile_opening == NodeOpening::Closed {
            self.readings.profile.close();
        }
        changed
    }
}

impl GroupNode for PowerGroup {
    type Parent = HardwareMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, _input: HardwareInput<'node>) -> PowerInput<'node> {
        self.power_input()
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Plug(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        _input: HardwareInput<'node>,
        config: &'node Config,
        clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self.icon_view(config),
            value: self.headline_view(config, clock),
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &HardwareGroupKey,
        message: PowerMessage,
        _input: HardwareInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PowerMessage> {
        match message {
            PowerMessage::Battery(delivery) => {
                self.receive_battery(group_key, delivery, config, clock)
            }
            PowerMessage::ChargeCurveLoaded(curve) => {
                self.readings.charge_curve.loaded(curve);
                NodeAction::None
            }
            PowerMessage::ProfileControl(control_message) => {
                let committed = self
                    .readings
                    .profile
                    .update(&self.readings.system_bus, control_message, clock)
                    .map(PowerMessage::ProfileControl);
                [
                    committed.into(),
                    self.reading_changed(group_key, PowerIndicatorKey::PowerProfile, config, clock),
                ]
                .into_iter()
                .collect()
            }
            PowerMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(PowerIndicatorMessage::ProfileSlider(slider_message)) => self
                    .readings
                    .profile
                    .update_control(&self.readings.system_bus, slider_message)
                    .map(PowerMessage::ProfileControl)
                    .into(),
                ChildEvent::Node(PowerIndicatorMessage::SwitchToProfile(profile)) => {
                    commit_profile_switch(&self.readings.system_bus, profile)
                        .map(PowerMessage::ProfileControl)
                        .into()
                }
                event => {
                    let input = PowerInput {
                        readings: &self.readings,
                        group_state: &self.state,
                    };
                    Self::update_indicator(
                        &mut self.indicators,
                        KeyedChildEvent { key, event },
                        input,
                        group_key,
                        &self.state,
                        config,
                        clock,
                    )
                }
            },
            PowerMessage::State(message) => self.state_changed(group_key, message),
        }
    }

    fn subscription(
        &self,
        _input: HardwareInput<'_>,
        config: &Config,
    ) -> Subscription<PowerMessage> {
        let system_bus = &self.readings.system_bus;
        let battery_readers = self.liveness_among(self.indicators.keys().copied(), &self.state);
        let battery = if battery_readers == Liveness::Closed {
            Subscription::none()
        } else {
            system_bus
                .subscription(|system_bus| source_subscription(BatterySource { system_bus }))
                .map(PowerMessage::Battery)
        };
        let profile_readers = self.liveness_among(
            [
                PowerIndicatorKey::PowerProfile,
                PowerIndicatorKey::PowerFlow,
                PowerIndicatorKey::BatteryTimeLeft,
            ],
            &self.state,
        );
        let profile_feeds = if profile_readers == Liveness::Closed {
            Subscription::none()
        } else {
            Subscription::batch([
                system_bus
                    .subscription(|system_bus| {
                        source_subscription(ProfileStatusSource { system_bus })
                    })
                    .map(ProfileControlMessage::Status),
                system_bus
                    .subscription(|system_bus| source_subscription(ConditionsSource { system_bus }))
                    .map(ProfileControlMessage::Conditions),
            ])
            .map(PowerMessage::ProfileControl)
        };
        Subscription::batch([
            battery,
            profile_feeds,
            self.indicator_subscriptions(self.power_input(), &self.state, config),
        ])
    }
}
