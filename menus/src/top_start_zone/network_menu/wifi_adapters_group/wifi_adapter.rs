use corredo::{
    engagement::Engagement,
    popovers::{MenuRow, MenuRowContent, MenuRowEmphasis},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{Caption, Section, SectionBody, SectionContent},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotFetch,
    network_connectivity::{
        icmp_gateway_latency::GatewayLatencies,
        network_manager_proxies::RadioPower,
        wifi_connection::{WifiAdapter, WifiAdapterDetails, WifiDetails},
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
use crate::{
    group_indicators::{
        node_tree::{
            BusLink, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
            NodeStateMessage, PanelItem, PanelNode, PinState,
        },
        subscribed_snapshot::SubscribedSnapshot,
    },
    top_start_zone::network_menu::{
        discovery_freshness::DiscoveryFreshness,
        interface_address_sections::{AddressFamily, InterfaceDnsIndicator},
    },
};

pub struct WifiAdapterReadings {
    pub adapter: WifiAdapter,
    pub radio_power: RadioPower,
    pub freshness: DiscoveryFreshness,
    pub details: SubscribedSnapshot<WifiDetails>,
    pub gateway_latencies: SubscribedSnapshot<GatewayLatencies>,
}

impl WifiAdapterReadings {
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
    pub readings: WifiAdapterReadings,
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
    Details(Box<SnapshotFetch<WifiDetails>>),
    GatewayLatencies(SnapshotFetch<GatewayLatencies>),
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
    #[must_use]
    pub fn new(
        name: NodeName,
        adapter: WifiAdapter,
        radio_power: RadioPower,
        freshness: DiscoveryFreshness,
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
            readings: WifiAdapterReadings {
                adapter,
                radio_power,
                freshness,
                details: SubscribedSnapshot::default(),
                gateway_latencies: SubscribedSnapshot::default(),
            },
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

    pub(super) fn row_input(&self) -> &'_ WifiAdapterReadings {
        &self.readings
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
    ) -> Element<'node, WifiAdapterMessage> {
        self.signal
            .view(config, clock, place, self.row_input(), &self.state)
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
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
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
                            AdapterSignal::icon_view(config, &self.readings)
                                .map(WifiAdapterMessage::Signal),
                        )
                        .value(
                            AdapterSignal::value_view(config, &self.readings)
                                .map(WifiAdapterMessage::Signal),
                        )
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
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
                self.headline_view(config, clock, placement)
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
                self.readings.details.receive(*delivery, clock);
                NodeAction::None
            }
            WifiAdapterMessage::GatewayLatencies(delivery) => {
                self.readings.gateway_latencies.receive(delivery, clock);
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
                    .snapshot_subscription::<WifiDetails>(|bus| bus)
                    .map(|delivery| WifiAdapterMessage::Details(Box::new(delivery))),
                self.system_bus
                    .snapshot_subscription::<GatewayLatencies>(|bus| bus)
                    .map(WifiAdapterMessage::GatewayLatencies),
            ])
        } else {
            Subscription::none()
        }
    }
}
