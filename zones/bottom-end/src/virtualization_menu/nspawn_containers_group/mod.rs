use std::collections::BTreeMap;

use sottomano_panel_nodes::group_indicators::node_tree::{
    GroupNode, KeyedGroupMessage, ListedIndicator, group_state_changed, replace_indicators,
};
use sottomano_surfaces::{
    glyph_icons::icon_glyph::IconGlyph, menu_handles::menu_group_keys::VirtualizationGroupKey,
};

use crate::virtualization_menu::{VirtualizationMenu, menu_routing::VirtualizationMenuMessage};
pub mod nspawn_container_indicator;
use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::{Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, ChildEvent, DrawPlacement, GroupHeadline, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage, NodeValue,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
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
    pub indicators: BTreeMap<GuestName, Box<dyn IndicatorNode<NspawnContainersGroup>>>,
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
            indicators: BTreeMap::new(),
            state: GroupState::default(),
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for NspawnContainersGroup {
    type ChildKey = GuestName;
    type Child = dyn IndicatorNode<NspawnContainersGroup>;
    type ChildMessage = NspawnSwitchPressed;
    type ChildInput<'parent> = &'parent NspawnReadings;
    type Message = NspawnContainersMessage;

    fn child_keys(&self) -> impl Iterator<Item = GuestName> {
        self.indicators.keys().cloned()
    }
}

impl Display for NspawnContainersGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::NspawnContainers.title())
    }
}

impl NspawnContainersGroup {
    fn reconcile_containers(&mut self, group_key: VirtualizationGroupKey) {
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
        replace_indicators(&mut self.indicators, containers, &group_key, &self.state);
    }
}

impl GroupNode for NspawnContainersGroup {
    type Parent = VirtualizationMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                NspawnContainerIndicator::discovered_glyph(),
                "Each container",
                NspawnContainerIndicator::listed_sections(),
            )
            .pressed(&NspawnContainerIndicator::listed_presses()),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input(&self, (): ()) -> &NspawnReadings {
        &self.readings
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Hexagon(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Shown(
                NodeValue::from(&self.readings.readout)
                    .view(config, |_reading| Space::new().into()),
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &VirtualizationGroupKey,
        message: NspawnContainersMessage,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<NspawnContainersMessage> {
        match message {
            NspawnContainersMessage::Containers(delivery) => {
                self.readings.readout.receive(delivery, clock);
                self.reconcile_containers(*group_key);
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
            NspawnContainersMessage::Indicator(KeyedChildEvent { key, event }) => {
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    &self.readings,
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            NspawnContainersMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.readings.switches.adopt_buses(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(&self, _input: (), _config: &Config) -> Subscription<NspawnContainersMessage> {
        let switches = self
            .readings
            .switches
            .subscription(|guest_name| self.liveness_among([guest_name.clone()], &self.state))
            .map(NspawnContainersMessage::Switch);
        let readout = match self
            .liveness_among(self.child_keys(), &self.state)
            .min(self.state.liveness())
        {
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

impl From<KeyedGroupMessage<VirtualizationGroupKey, NspawnContainersMessage>>
    for VirtualizationMenuMessage
{
    fn from(keyed: KeyedGroupMessage<VirtualizationGroupKey, NspawnContainersMessage>) -> Self {
        VirtualizationMenuMessage::NspawnContainers(keyed.message)
    }
}

impl TryFrom<VirtualizationMenuMessage> for NspawnContainersMessage {
    type Error = VirtualizationMenuMessage;

    fn try_from(message: VirtualizationMenuMessage) -> Result<Self, VirtualizationMenuMessage> {
        match message {
            VirtualizationMenuMessage::NspawnContainers(message) => Ok(message),
            other => Err(other),
        }
    }
}
