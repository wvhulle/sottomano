pub mod nspawn_container_indicator;
use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState,
    HeadlineValue, IndicatorNode, KeyedChildEvent, Liveness, NodeAction, NodeGestures,
    NodeStateMessage, NodeValue, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::guest_indicators::GuestName,
};
use sottomano_system_readings::{
    Source,
    nspawn_containers::machined_nspawn_containers::{
        NspawnContainersReadout, NspawnContainersReadoutSource,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::nspawn_container_indicator::{
    CONTAINER_SWITCH_FACE, NspawnContainerIndicator, NspawnSwitchPressed,
};
use super::guest_switches::{GuestSwitchDelivery, GuestSwitches};

#[derive(Default)]
pub struct NspawnReadings {
    pub readout: LatestSourceValue<NspawnContainersReadoutSource>,
    pub switches: GuestSwitches,
}

pub struct NspawnContainersGroup {
    pub readings: NspawnReadings,
    pub system_bus: BusLink<SystemBus>,
    pub indicators: ChildNodes<NspawnContainersGroup>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum NspawnContainersMessage {
    Containers(
        Result<NspawnContainersReadout, <NspawnContainersReadoutSource as Source>::SourceError>,
    ),
    Switch(GuestSwitchDelivery),
    Indicator(KeyedChildEvent<GuestName, NspawnSwitchPressed>),
    State(NodeStateMessage),
}

impl Default for NspawnContainersGroup {
    fn default() -> Self {
        Self {
            readings: NspawnReadings::default(),
            system_bus: BusLink::Connecting,
            indicators: ChildNodes::default(),
            state: GroupState::from(IndicatorGroupKey::sole(
                IndicatorGroupFamily::NspawnContainers,
            )),
        }
    }
}

impl From<KeyedChildEvent<GuestName, NspawnSwitchPressed>> for NspawnContainersMessage {
    fn from(event: KeyedChildEvent<GuestName, NspawnSwitchPressed>) -> Self {
        NspawnContainersMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for NspawnContainersMessage {
    fn from(message: NodeStateMessage) -> Self {
        NspawnContainersMessage::State(message)
    }
}

impl Index<GuestName> for NspawnContainersGroup {
    type Output = dyn IndicatorNode<NspawnContainersGroup>;

    fn index(&self, key: GuestName) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for NspawnContainersGroup {
    type ChildKey = GuestName;
    type Child = dyn IndicatorNode<NspawnContainersGroup>;
    type ChildMessage = NspawnSwitchPressed;
    type ChildInput<'parent> = &'parent NspawnReadings;
    type Message = NspawnContainersMessage;

    fn child_keys(&self) -> impl Iterator<Item = GuestName> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for NspawnContainersGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::NspawnContainers.title())
    }
}

impl NspawnContainersGroup {
    fn reconcile_containers(&mut self) {
        let Some(readout) = self.readings.readout.get() else {
            return;
        };
        let service_names = readout
            .containers
            .iter()
            .filter_map(|container| {
                let service_name = container.controllable_service()?;
                Some((
                    GuestName::from(container.machine_name.clone()),
                    service_name.to_owned(),
                ))
            })
            .collect();
        let containers = readout
            .containers
            .iter()
            .cloned()
            .map(|container| {
                (
                    GuestName::from(container.machine_name.clone()),
                    NspawnContainerIndicator::from(container),
                )
            })
            .collect();
        self.readings
            .switches
            .adopt_units(service_names, &CONTAINER_SWITCH_FACE, &self.system_bus);
        self.indicators.replace_quiet(&self.state, containers);
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, NspawnContainersMessage>> {
        self.indicators
            .menu_rows(&self.readings, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, NspawnContainersMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::Hexagon(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Shown(
                    NodeValue::from(&self.readings.readout)
                        .view(config, |_reading| Space::new().into()),
                ),
                gestures: NodeGestures::default(),
            },
            &self.readings,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators
            .named_card(row, &self.readings, config, clock)
    }

    pub fn update(
        &mut self,
        message: NspawnContainersMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<NspawnContainersMessage> {
        match message {
            NspawnContainersMessage::Containers(delivery) => {
                self.readings.readout.receive(delivery, clock);
                self.reconcile_containers();
                NodeAction::None
            }
            NspawnContainersMessage::Switch(delivery) => self
                .readings
                .switches
                .receive(delivery, clock)
                .map(NspawnContainersMessage::Switch)
                .into(),
            NspawnContainersMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::Node(NspawnSwitchPressed),
            }) => self
                .readings
                .switches
                .press(key)
                .map(NspawnContainersMessage::Switch)
                .into(),
            NspawnContainersMessage::Indicator(KeyedChildEvent { key, event }) => self
                .indicators
                .update(key, event, &self.readings, &self.state, config, clock),
            NspawnContainersMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.readings.switches.adopt_buses(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<NspawnContainersMessage> {
        let switches = self
            .readings
            .switches
            .subscription(|guest_name| self.indicators.liveness(guest_name.clone(), &self.state))
            .map(NspawnContainersMessage::Switch);
        let readout = match self.indicators.widest_liveness(&self.state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(NspawnContainersReadoutSource { system_bus })
                })
                .map(NspawnContainersMessage::Containers),
        };
        Subscription::batch([readout, switches])
    }
}
