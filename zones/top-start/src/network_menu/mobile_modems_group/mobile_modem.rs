use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
    PanelItem, PanelNode, PinState, Presence,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    network_connectivity::{
        modem_manager_mobile::{BearerTraffic, Mobile, MobileModemsSource},
        network_manager_proxies::RadioPower,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use super::{
    all_radios::{ALL_MOBILE_RADIOS_NAME, AllMobileRadios, AllMobileRadiosMessage},
    modem_address::ModemAddress,
    modem_connection::{ModemConnection, ModemConnectionMessage},
    modem_data::{MOBILE_DATA_NAME, ModemData},
    modem_signal::{MODEM_SIGNAL_NAME, ModemSignal},
};
use crate::network_menu::interface_address_sections::AddressFamily;

#[derive(Clone, Copy)]
pub struct MobileModemRowFromParent<'parent> {
    pub modem: &'parent Mobile,
    pub any_radio_power: &'parent RadioPower,
    pub discovery: &'parent LatestSourceValue<MobileModemsSource>,
}

pub struct MobileModemGroup {
    pub name: NodeName,
    pub modem: Mobile,
    pub any_radio_power: RadioPower,
    pub signal: ModemSignal,
    pub connection: ModemConnection,
    pub ipv4_address: ModemAddress,
    pub ipv6_address: ModemAddress,
    pub data: ModemData,
    pub all_radios: AllMobileRadios,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum MobileModemMessage {
    Signal(NodeStateMessage),
    Connection(ModemConnectionMessage),
    Ipv4Address(NodeStateMessage),
    Ipv6Address(NodeStateMessage),
    Data(NodeStateMessage),
    AllRadios(AllMobileRadiosMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for MobileModemMessage {
    fn from(message: NodeStateMessage) -> Self {
        MobileModemMessage::State(message)
    }
}

impl MobileModemGroup {
    pub(super) fn row_input<'node>(
        &'node self,
        discovery: &'node LatestSourceValue<MobileModemsSource>,
    ) -> MobileModemRowFromParent<'node> {
        MobileModemRowFromParent {
            modem: &self.modem,
            any_radio_power: &self.any_radio_power,
            discovery,
        }
    }

    #[must_use]
    pub fn new(
        name: NodeName,
        modem: Mobile,
        any_radio_power: RadioPower,
        system_bus: &BusLink<SystemBus>,
    ) -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::MobileModems,
            modem.modem_path.clone(),
        ));
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            name,
            modem,
            any_radio_power,
            signal: ModemSignal {
                state: row_state(MODEM_SIGNAL_NAME),
            },
            connection: ModemConnection {
                system_bus: system_bus.clone(),
                state: row_state(ModemConnection::NAME),
            },
            ipv4_address: ModemAddress {
                family: AddressFamily::Ipv4,
                state: row_state(AddressFamily::Ipv4.title()),
            },
            ipv6_address: ModemAddress {
                family: AddressFamily::Ipv6,
                state: row_state(AddressFamily::Ipv6.title()),
            },
            data: ModemData {
                state: row_state(MOBILE_DATA_NAME),
            },
            all_radios: AllMobileRadios {
                system_bus: system_bus.clone(),
                state: row_state(ALL_MOBILE_RADIOS_NAME),
            },
            state,
        }
    }

    fn headline_view<'node>(
        &'node self,
        discovery: &'node LatestSourceValue<MobileModemsSource>,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
    ) -> Element<'node, MobileModemMessage> {
        self.signal
            .view(config, clock, place, self.row_input(discovery), &self.state)
            .map(MobileModemMessage::Signal)
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        discovery: &'node LatestSourceValue<MobileModemsSource>,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, MobileModemMessage>) -> Placed,
    ) -> Vec<Placed> {
        let row_input = self.row_input(discovery);
        let input = self.row_input(discovery);
        let signal_row = (shown(&self.signal.state)).then(|| {
            placed(
                &self.signal.state,
                self.signal
                    .view(config, clock, place, input, &self.state)
                    .map(MobileModemMessage::Signal),
            )
        });
        let connection_row = (self.presence_of_connection(discovery) == Presence::Listed
            && shown(&self.connection.state))
        .then(|| {
            placed(
                &self.connection.state,
                self.connection
                    .view(config, clock, place, input, &self.state)
                    .map(MobileModemMessage::Connection),
            )
        });
        let address_rows = [&self.ipv4_address, &self.ipv6_address]
            .into_iter()
            .filter(|address| {
                address.presence(row_input) == Presence::Listed && shown(&address.state)
            })
            .map(|address| match address.family {
                AddressFamily::Ipv4 => placed(
                    &address.state,
                    address
                        .view(config, clock, place, input, &self.state)
                        .map(MobileModemMessage::Ipv4Address),
                ),
                AddressFamily::Ipv6 => placed(
                    &address.state,
                    address
                        .view(config, clock, place, input, &self.state)
                        .map(MobileModemMessage::Ipv6Address),
                ),
            });
        let data_row = (self.presence_of_data(discovery) == Presence::Listed
            && shown(&self.data.state))
        .then(|| {
            placed(
                &self.data.state,
                self.data
                    .view(config, clock, place, input, &self.state)
                    .map(MobileModemMessage::Data),
            )
        });
        let all_radios_row = (shown(&self.all_radios.state)).then(|| {
            placed(
                &self.all_radios.state,
                self.all_radios
                    .view(config, clock, place, input, &self.state)
                    .map(MobileModemMessage::AllRadios),
            )
        });
        signal_row
            .into_iter()
            .chain(connection_row)
            .chain(address_rows)
            .chain(data_row)
            .chain(all_radios_row)
            .collect()
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        discovery: &'node LatestSourceValue<MobileModemsSource>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, MobileModemMessage>> {
        self.placed_rows(
            discovery,
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |_| true,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    #[must_use]
    pub fn card(
        &self,
        discovery: &LatestSourceValue<MobileModemsSource>,
        config: &Config,
        row: &NodeName,
        clock: Clock,
    ) -> Option<HoverCard> {
        let headline_name = self.signal.name();
        let row = self.state.headline_row(row, &headline_name);
        let input = self.row_input(discovery);
        match row {
            name if *name == self.signal.name() => {
                Some(self.signal.hover_card(config, clock, input, &self.state))
            }
            name if *name == self.connection.name() => {
                Some(
                    self.connection
                        .hover_card(config, clock, input, &self.state),
                )
            }
            name if *name == self.ipv4_address.name() => {
                Some(
                    self.ipv4_address
                        .hover_card(config, clock, input, &self.state),
                )
            }
            name if *name == self.ipv6_address.name() => {
                Some(
                    self.ipv6_address
                        .hover_card(config, clock, input, &self.state),
                )
            }
            name if *name == self.data.name() => {
                Some(self.data.hover_card(config, clock, input, &self.state))
            }
            name if *name == self.all_radios.name() => {
                Some(
                    self.all_radios
                        .hover_card(config, clock, input, &self.state),
                )
            }
            _ => None,
        }
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MobileModemMessage> {
        NodeAction::Batch(vec![
            self.signal
                .update(message.clone(), config, clock, &self.state)
                .map(MobileModemMessage::Signal),
            self.connection
                .update(
                    ModemConnectionMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(MobileModemMessage::Connection),
            self.ipv4_address
                .update(message.clone(), config, clock, &self.state)
                .map(MobileModemMessage::Ipv4Address),
            self.ipv6_address
                .update(message.clone(), config, clock, &self.state)
                .map(MobileModemMessage::Ipv6Address),
            self.data
                .update(message.clone(), config, clock, &self.state)
                .map(MobileModemMessage::Data),
            self.all_radios
                .update(
                    AllMobileRadiosMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(MobileModemMessage::AllRadios),
        ])
    }

    #[must_use]
    pub fn presence_of_connection(
        &self,
        discovery: &LatestSourceValue<MobileModemsSource>,
    ) -> Presence {
        let row_input = self.row_input(discovery);
        match row_input.modem.radio_power() {
            RadioPower::On => Presence::Listed,
            RadioPower::Off => Presence::Unlisted,
        }
    }

    #[must_use]
    pub fn presence_of_data(&self, discovery: &LatestSourceValue<MobileModemsSource>) -> Presence {
        let row_input = self.row_input(discovery);
        match row_input.modem.traffic {
            BearerTraffic::Counted { .. } => Presence::Listed,
            BearerTraffic::Uncounted => Presence::Unlisted,
        }
    }
}

impl PanelNode for MobileModemGroup {
    type Message = MobileModemMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<MobileModemsSource>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        discovery: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, MobileModemMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, MobileModemMessage> {
            IconGlyph::from(Phosphor::SimCard(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name.to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.headline_view(
                        discovery,
                        config,
                        clock,
                        DrawPlacement::Handle(Engagement::default()),
                    ))
                    .toggles(self.state.toggles(config, [])),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(
                            ModemSignal::icon_view(config, self.row_input(discovery))
                                .map(MobileModemMessage::Signal),
                        )
                        .value(
                            ModemSignal::value_view(config, self.row_input(discovery))
                                .map(MobileModemMessage::Signal),
                        )
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        discovery,
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        |state| state.effective_pin(&self.state) == PinState::Pinned,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => row![
                icon_view(config),
                self.headline_view(discovery, config, clock, placement)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: MobileModemMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<MobileModemMessage> {
        match message {
            MobileModemMessage::Signal(message) => self
                .signal
                .update(message, config, clock, &self.state)
                .map(MobileModemMessage::Signal),
            MobileModemMessage::Connection(message) => self
                .connection
                .update(message, config, clock, &self.state)
                .map(MobileModemMessage::Connection),
            MobileModemMessage::Ipv4Address(message) => self
                .ipv4_address
                .update(message, config, clock, &self.state)
                .map(MobileModemMessage::Ipv4Address),
            MobileModemMessage::Ipv6Address(message) => self
                .ipv6_address
                .update(message, config, clock, &self.state)
                .map(MobileModemMessage::Ipv6Address),
            MobileModemMessage::Data(message) => self
                .data
                .update(message, config, clock, &self.state)
                .map(MobileModemMessage::Data),
            MobileModemMessage::AllRadios(message) => self
                .all_radios
                .update(message, config, clock, &self.state)
                .map(MobileModemMessage::AllRadios),
            MobileModemMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            MobileModemMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
