use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, IndicatorNode,
    KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::mobile_modem_indicators::MobileModemIndicatorKey,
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
    all_radios::AllMobileRadios, modem_address::ModemAddress, modem_connection::ModemConnection,
    modem_data::ModemData, modem_signal::ModemSignal,
};
use crate::network_menu::interface_address_sections::AddressFamily;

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
    pub indicators: ChildNodes<MobileModemGroup>,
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
        &self.indicators[key]
    }
}

impl PanelNode for MobileModemGroup {
    type ChildKey = MobileModemIndicatorKey;
    type Child = dyn IndicatorNode<MobileModemGroup>;
    type ChildMessage = ModemIndicatorMessage;
    type ChildInput<'parent> = MobileModemInput<'parent>;
    type Message = MobileModemMessage;

    fn child_keys(&self) -> impl Iterator<Item = MobileModemIndicatorKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for MobileModemGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name.to_string())
    }
}

impl MobileModemGroup {
    #[must_use]
    pub fn new(
        name: NodeName,
        modem: Mobile,
        any_radio_power: RadioPower,
        system_bus: &BusLink<SystemBus>,
    ) -> Self {
        let state = GroupState::from(IndicatorGroupKey::durable(
            IndicatorGroupFamily::MobileModems,
            modem.modem_path.clone(),
        ));
        Self {
            name,
            modem,
            any_radio_power,
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    MobileModemIndicatorKey::Signal,
                    ModemSignal::default(),
                )
                .quiet(
                    &state,
                    MobileModemIndicatorKey::Connection,
                    ModemConnection::default(),
                )
                .quiet(
                    &state,
                    MobileModemIndicatorKey::Ipv4Address,
                    ModemAddress::from(AddressFamily::Ipv4),
                )
                .quiet(
                    &state,
                    MobileModemIndicatorKey::Ipv6Address,
                    ModemAddress::from(AddressFamily::Ipv6),
                )
                .quiet(
                    &state,
                    MobileModemIndicatorKey::MobileData,
                    ModemData::default(),
                )
                .quiet(
                    &state,
                    MobileModemIndicatorKey::AllRadios,
                    AllMobileRadios::default(),
                ),
            state,
            system_bus: system_bus.clone(),
        }
    }

    fn input<'parent>(
        &'parent self,
        readings: &'parent LatestSourceValue<MobileModemsSource>,
    ) -> MobileModemInput<'parent> {
        MobileModemInput {
            modem: &self.modem,
            any_radio_power: self.any_radio_power,
            discovery: readings,
            system_bus: &self.system_bus,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        readings: &'node LatestSourceValue<MobileModemsSource>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, MobileModemMessage>> {
        self.indicators
            .menu_rows(self.input(readings), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        readings: &'node LatestSourceValue<MobileModemsSource>,
    ) -> Element<'node, MobileModemMessage> {
        let input = self.input(readings);
        let icon = match placement {
            DrawPlacement::PanelItem => {
                self.indicators
                    .icon(MobileModemIndicatorKey::Signal, input, config, clock)
            }
            DrawPlacement::GroupRow(_)
            | DrawPlacement::IndicatorRow(_)
            | DrawPlacement::Handle(_) => IconGlyph::from(Phosphor::SimCard(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
        };
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon,
                value: self
                    .indicators
                    .value(MobileModemIndicatorKey::Signal, input, config, clock),
                gestures: NodeGestures::default(),
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    pub fn update(
        &mut self,
        message: MobileModemMessage,
        readings: &'_ LatestSourceValue<MobileModemsSource>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MobileModemMessage> {
        match message {
            MobileModemMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = MobileModemInput {
                    modem: &self.modem,
                    any_radio_power: self.any_radio_power,
                    discovery: readings,
                    system_bus: &self.system_bus,
                };
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
            MobileModemMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    #[must_use]
    pub fn card(
        &self,
        readings: &'_ LatestSourceValue<MobileModemsSource>,
        row: &NodeName,
        config: &Config,
        clock: Clock,
    ) -> CardOffer {
        let headline = NodeName::Named(MobileModemIndicatorKey::Signal.to_string().into());
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            self.input(readings),
            config,
            clock,
        )
    }
}
