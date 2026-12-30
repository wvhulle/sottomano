use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, DrawPlacement, GroupHeadline, GroupNode, GroupState, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, NodeAction, NodeGestures, NodeStateMessage,
    group_state_changed, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, NodeName},
    indicator_keys::mobile_modem_indicators::MobileModemIndicatorKey,
    menu_handles::menu_group_keys::NetworkGroupKey,
};
use sottomano_system_readings::{
    network_connectivity::{
        modem_manager_mobile::{Mobile, MobileModemsSource},
        network_manager_proxies::RadioPower,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use super::{
    all_radios::AllMobileRadios, any_radio_power, modem_address::ModemAddress,
    modem_connection::ModemConnection, modem_data::ModemData, modem_signal::ModemSignal,
};
use crate::network_menu::{
    NetworkInput, NetworkMenu, interface_address_sections::AddressFamily,
    menu_routing::NetworkMenuMessage,
};

#[derive(Clone, Copy)]
pub struct MobileModemInput<'parent> {
    pub modem: &'parent Mobile,
    pub any_radio_power: RadioPower,
    pub discovery: &'parent LatestSourceValue<MobileModemsSource>,
    pub system_bus: &'parent BusLink<SystemBus>,
}

#[derive(Debug, Clone, Copy)]
pub enum ModemIndicatorMessage {
    ConnectionToggled,
    AllRadiosToggled,
}

pub struct MobileModemGroup {
    pub name: NodeName,
    pub modem: Mobile,
    pub any_radio_power: RadioPower,
    pub indicators: BTreeMap<MobileModemIndicatorKey, Box<dyn IndicatorNode<MobileModemGroup>>>,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum MobileModemMessage {
    Indicator(KeyedChildEvent<MobileModemIndicatorKey, ModemIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<MobileModemIndicatorKey, ModemIndicatorMessage>> for MobileModemMessage {
    fn from(event: KeyedChildEvent<MobileModemIndicatorKey, ModemIndicatorMessage>) -> Self {
        MobileModemMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for MobileModemMessage {
    fn from(message: NodeStateMessage) -> Self {
        MobileModemMessage::State(message)
    }
}

impl Index<MobileModemIndicatorKey> for MobileModemGroup {
    type Output = dyn IndicatorNode<MobileModemGroup>;

    fn index(&self, key: MobileModemIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for MobileModemGroup {
    type ChildKey = MobileModemIndicatorKey;
    type Child = dyn IndicatorNode<MobileModemGroup>;
    type ChildMessage = ModemIndicatorMessage;
    type ChildInput<'parent> = MobileModemInput<'parent>;
    type Message = MobileModemMessage;

    fn child_keys(&self) -> impl Iterator<Item = MobileModemIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for MobileModemGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name.to_string())
    }
}

impl MobileModemGroup {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::SimCard(Weight::Regular).into()
    }

    pub(crate) fn listed_indicators()
    -> BTreeMap<MobileModemIndicatorKey, Box<dyn IndicatorNode<MobileModemGroup>>> {
        let indicators: [(
            MobileModemIndicatorKey,
            Box<dyn IndicatorNode<MobileModemGroup>>,
        ); 6] = [
            (
                MobileModemIndicatorKey::Signal,
                Box::new(ModemSignal::default()),
            ),
            (
                MobileModemIndicatorKey::Connection,
                Box::new(ModemConnection::default()),
            ),
            (
                MobileModemIndicatorKey::Ipv4Address,
                Box::new(ModemAddress::from(AddressFamily::Ipv4)),
            ),
            (
                MobileModemIndicatorKey::Ipv6Address,
                Box::new(ModemAddress::from(AddressFamily::Ipv6)),
            ),
            (
                MobileModemIndicatorKey::MobileData,
                Box::new(ModemData::default()),
            ),
            (
                MobileModemIndicatorKey::AllRadios,
                Box::new(AllMobileRadios::default()),
            ),
        ];
        BTreeMap::from(indicators)
    }

    #[must_use]
    pub fn new(
        name: NodeName,
        modem: Mobile,
        any_radio_power: RadioPower,
        system_bus: &BusLink<SystemBus>,
    ) -> Self {
        let state = GroupState::default();
        Self {
            name,
            modem,
            any_radio_power,
            indicators: Self::listed_indicators(),
            state,
            system_bus: system_bus.clone(),
        }
    }
}

impl GroupNode for MobileModemGroup {
    type Parent = NetworkMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn parent_reading_changed(
        &mut self,
        _group_key: &NetworkGroupKey,
        input: NetworkInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<MobileModemMessage> {
        if let Some(mobile_modems) = input.readings.mobile_modems.get()
            && let Some(preceding_modems) = mobile_modems
                .modems
                .iter()
                .position(|modem| modem.modem_path == self.modem.modem_path)
        {
            self.name = NodeName::numbered_from_second(
                IndicatorGroupFamily::MobileModems.title(),
                preceding_modems,
            );
            self.modem = mobile_modems.modems[preceding_modems].clone();
            self.any_radio_power = any_radio_power(mobile_modems);
        }
        NodeAction::None
    }

    fn child_input<'node>(&'node self, input: NetworkInput<'node>) -> MobileModemInput<'node> {
        let readings = &input.readings.mobile_modems;
        MobileModemInput {
            modem: &self.modem,
            any_radio_power: self.any_radio_power,
            discovery: readings,
            system_bus: &self.system_bus,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn headline<'node>(
        &'node self,
        input: NetworkInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let input = self.child_input(input);
        let icon = match placement {
            DrawPlacement::PanelItem => self[MobileModemIndicatorKey::Signal].headline_icon(
                MobileModemIndicatorKey::Signal,
                input,
                config,
                clock,
            ),
            DrawPlacement::GroupRow(_)
            | DrawPlacement::IndicatorRow(_)
            | DrawPlacement::Handle(_) => self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
        };
        GroupHeadline {
            title: self.to_string(),
            icon,
            value: self[MobileModemIndicatorKey::Signal].headline_value(
                MobileModemIndicatorKey::Signal,
                input,
                config,
                clock,
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: NetworkInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[MobileModemIndicatorKey::Signal].hover_card(self.child_input(input), config, clock)
    }

    fn update(
        &mut self,
        group_key: &NetworkGroupKey,
        message: MobileModemMessage,
        input: NetworkInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MobileModemMessage> {
        let readings = &input.readings.mobile_modems;
        match message {
            MobileModemMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = MobileModemInput {
                    modem: &self.modem,
                    any_radio_power: self.any_radio_power,
                    discovery: readings,
                    system_bus: &self.system_bus,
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
            MobileModemMessage::State(message) => {
                self.system_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: NetworkInput<'_>,
        _config: &Config,
    ) -> Subscription<MobileModemMessage> {
        Subscription::none()
    }
}

impl From<KeyedGroupMessage<NetworkGroupKey, MobileModemMessage>> for NetworkMenuMessage {
    fn from(keyed: KeyedGroupMessage<NetworkGroupKey, MobileModemMessage>) -> Self {
        let NetworkGroupKey::MobileModem(modem_path) = keyed.key else {
            unreachable!("only a modem sends modem messages")
        };
        NetworkMenuMessage::MobileModem(modem_path, keyed.message)
    }
}

impl TryFrom<NetworkMenuMessage> for MobileModemMessage {
    type Error = NetworkMenuMessage;

    fn try_from(message: NetworkMenuMessage) -> Result<Self, NetworkMenuMessage> {
        match message {
            NetworkMenuMessage::MobileModem(_modem_path, message) => Ok(message),
            other => Err(other),
        }
    }
}
