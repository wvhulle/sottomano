use std::sync::Arc;

use corredo::{
    engagement::Engagement,
    popovers::{MenuRow, MenuRowContent, MenuRowEmphasis},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage,
    PanelItem, PanelNode, PinState,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{polled_subscription, pushed_subscription},
        clock::Clock,
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent},
        latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        icmp_gateway_latency::{GatewayLatencies, RoutedGateways},
        network_manager_proxies::RadioPower,
        wifi_connection::{Wifi, WifiAdapter, WifiAdapterDetails, WifiDetails},
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use super::{
    adapter_address::AdapterAddress,
    adapter_connection::{AdapterConnection, AdapterConnectionMessage},
    adapter_dns::AdapterDns,
    adapter_signal::{AdapterSignal, SIGNAL_NAME},
    all_radios::{ALL_WIFI_RADIOS_NAME, AllWifiRadios, AllWifiRadiosMessage},
};
use crate::network_menu::interface_address_sections::{AddressFamily, InterfaceDnsIndicator};

#[derive(Clone, Copy)]
pub struct WifiAdapterRowFromParent<'parent> {
    pub adapter: &'parent WifiAdapter,
    pub radio_power: &'parent RadioPower,
    pub discovery: &'parent LatestSourceValue<Wifi>,
    pub details: &'parent LatestSourceValue<WifiDetails>,
    pub gateway_latencies: &'parent LatestSourceValue<GatewayLatencies>,
    pub routed_gateways: &'parent LatestSourceValue<RoutedGateways>,
}

impl WifiAdapterRowFromParent<'_> {
    pub fn adapter_detail_section(
        &self,
        describe_adapter: impl Fn(&WifiAdapterDetails) -> SectionBody,
    ) -> Section {
        self.details.section(|details| {
            details
                .adapters
                .iter()
                .find(|adapter_details| adapter_details.device == self.adapter.device)
                .map_or_else(
                    || SectionBody {
                        caption: Caption::Uncaptioned,
                        content: SectionContent::Paragraph(
                            "the adapter is no longer listed".into(),
                        ),
                    },
                    &describe_adapter,
                )
        })
    }
}

pub struct WifiAdapterGroup {
    pub name: NodeName,
    pub adapter: WifiAdapter,
    pub radio_power: RadioPower,
    pub details: LatestSourceValue<WifiDetails>,
    pub gateway_latencies: LatestSourceValue<GatewayLatencies>,
    pub routed_gateways: LatestSourceValue<RoutedGateways>,
    pub signal: AdapterSignal,
    pub connection: AdapterConnection,
    pub ipv4_address: AdapterAddress,
    pub ipv6_address: AdapterAddress,
    pub dns: AdapterDns,
    pub all_radios: AllWifiRadios,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum WifiAdapterMessage {
    RoutedGateways(Result<Arc<RoutedGateways>, <RoutedGateways as Source>::SourceError>),
    Details(Box<Result<Arc<WifiDetails>, <WifiDetails as Source>::SourceError>>),
    GatewayLatencies(Result<Arc<GatewayLatencies>, <GatewayLatencies as Source>::SourceError>),
    Signal(NodeStateMessage),
    Connection(AdapterConnectionMessage),
    Ipv4Address(NodeStateMessage),
    Ipv6Address(NodeStateMessage),
    Dns(NodeStateMessage),
    AllRadios(AllWifiRadiosMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for WifiAdapterMessage {
    fn from(message: NodeStateMessage) -> Self {
        WifiAdapterMessage::State(message)
    }
}

impl WifiAdapterGroup {
    pub(super) fn row_input<'node>(
        &'node self,
        discovery: &'node LatestSourceValue<Wifi>,
    ) -> WifiAdapterRowFromParent<'node> {
        WifiAdapterRowFromParent {
            adapter: &self.adapter,
            radio_power: &self.radio_power,
            discovery,
            details: &self.details,
            gateway_latencies: &self.gateway_latencies,
            routed_gateways: &self.routed_gateways,
        }
    }

    #[must_use]
    pub fn new(
        name: NodeName,
        adapter: WifiAdapter,
        radio_power: RadioPower,
        system_bus: BusLink<SystemBus>,
    ) -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::WifiAdapters,
            adapter.device.clone(),
        ));
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
        Self {
            system_bus,
            name,
            adapter,
            radio_power,
            details: LatestSourceValue::default(),
            gateway_latencies: LatestSourceValue::default(),
            routed_gateways: LatestSourceValue::default(),
            signal: AdapterSignal {
                state: row_state(SIGNAL_NAME),
            },
            connection: AdapterConnection {
                state: row_state(AdapterConnection::NAME),
            },
            ipv4_address: AdapterAddress {
                family: AddressFamily::Ipv4,
                state: row_state(AddressFamily::Ipv4.title()),
            },
            ipv6_address: AdapterAddress {
                family: AddressFamily::Ipv6,
                state: row_state(AddressFamily::Ipv6.title()),
            },
            dns: AdapterDns {
                state: row_state(InterfaceDnsIndicator::NAME),
            },
            all_radios: AllWifiRadios {
                state: row_state(ALL_WIFI_RADIOS_NAME),
            },
            state,
        }
    }

    fn headline_view<'node>(
        &'node self,
        discovery: &'node LatestSourceValue<Wifi>,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
    ) -> Element<'node, WifiAdapterMessage> {
        self.signal
            .view(config, clock, place, self.row_input(discovery), &self.state)
            .map(WifiAdapterMessage::Signal)
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<WifiAdapterMessage> {
        NodeAction::Batch(vec![
            self.signal
                .update(message.clone(), config, clock, &self.state)
                .map(WifiAdapterMessage::Signal),
            self.connection
                .update(
                    AdapterConnectionMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(WifiAdapterMessage::Connection),
            self.ipv4_address
                .update(message.clone(), config, clock, &self.state)
                .map(WifiAdapterMessage::Ipv4Address),
            self.ipv6_address
                .update(message.clone(), config, clock, &self.state)
                .map(WifiAdapterMessage::Ipv6Address),
            self.dns
                .update(message.clone(), config, clock, &self.state)
                .map(WifiAdapterMessage::Dns),
            self.all_radios
                .update(
                    AllWifiRadiosMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(WifiAdapterMessage::AllRadios),
        ])
    }
}

impl PanelNode for WifiAdapterGroup {
    type Message = WifiAdapterMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<Wifi>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        discovery: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, WifiAdapterMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, WifiAdapterMessage> {
            IconGlyph::from(Phosphor::Broadcast(Weight::Regular))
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
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(
                            AdapterSignal::icon_view(config, self.row_input(discovery))
                                .map(WifiAdapterMessage::Signal),
                        )
                        .value(
                            AdapterSignal::value_view(config, self.row_input(discovery))
                                .map(WifiAdapterMessage::Signal),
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
        message: WifiAdapterMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<WifiAdapterMessage> {
        match message {
            WifiAdapterMessage::Details(delivery) => {
                self.details.receive_pushed(*delivery);
                NodeAction::None
            }
            WifiAdapterMessage::RoutedGateways(delivery) => {
                self.routed_gateways.receive_pushed(delivery);
                match self.routed_gateways.get() {
                    Some(_) => self.gateway_latencies.inputs_found(),
                    None => self.gateway_latencies.inputs_missing(),
                }
                NodeAction::None
            }
            WifiAdapterMessage::GatewayLatencies(delivery) => {
                self.gateway_latencies.receive_polled(delivery, clock);
                NodeAction::None
            }
            WifiAdapterMessage::Signal(message) => self
                .signal
                .update(message, config, clock, &self.state)
                .map(WifiAdapterMessage::Signal),
            WifiAdapterMessage::Connection(message) => self
                .connection
                .update(message, config, clock, &self.state)
                .map(WifiAdapterMessage::Connection),
            WifiAdapterMessage::Ipv4Address(message) => self
                .ipv4_address
                .update(message, config, clock, &self.state)
                .map(WifiAdapterMessage::Ipv4Address),
            WifiAdapterMessage::Ipv6Address(message) => self
                .ipv6_address
                .update(message, config, clock, &self.state)
                .map(WifiAdapterMessage::Ipv6Address),
            WifiAdapterMessage::Dns(message) => self
                .dns
                .update(message, config, clock, &self.state)
                .map(WifiAdapterMessage::Dns),
            WifiAdapterMessage::AllRadios(message) => self
                .all_radios
                .update(message, config, clock, &self.state)
                .map(WifiAdapterMessage::AllRadios),
            WifiAdapterMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                self.system_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            WifiAdapterMessage::State(message) => {
                self.system_bus.adopt(&message);

                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<WifiAdapterMessage> {
        let card_open = [
            self.signal.state.liveness(&self.state),
            self.connection.state.liveness(&self.state),
            self.ipv4_address.state.liveness(&self.state),
            self.ipv6_address.state.liveness(&self.state),
            self.dns.state.liveness(&self.state),
        ]
        .contains(&Liveness::Open);
        if card_open {
            Subscription::batch([
                self.system_bus
                    .subscription(pushed_subscription::<WifiDetails>)
                    .map(|delivery| WifiAdapterMessage::Details(Box::new(delivery))),
                self.system_bus
                    .subscription(pushed_subscription::<RoutedGateways>)
                    .map(WifiAdapterMessage::RoutedGateways),
                self.routed_gateways
                    .get()
                    .map_or_else(Subscription::none, |routed_gateways| {
                        polled_subscription::<GatewayLatencies>(routed_gateways.clone())
                    })
                    .map(WifiAdapterMessage::GatewayLatencies),
            ])
        } else {
            Subscription::none()
        }
    }
}
