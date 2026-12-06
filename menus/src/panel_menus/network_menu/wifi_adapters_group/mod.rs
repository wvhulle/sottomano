use iced::Element;
use sottomano_surfaces::hover_cards::hover_card_body::hover_card_source_delivery::HoverCard;
use sottomano_system_readings::SnapshotSource;

use self::{
    adapter_address_row::AdapterAddressRow, adapter_connection_row::AdapterConnectionRow,
    adapter_dns_row::AdapterDnsRow, adapter_signal_row::AdapterSignalRow,
    all_radios_row::AllRadiosRow,
};
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
            source_node::SourceNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
};

mod adapter_address_row;
mod adapter_connection_row;
mod adapter_dns_row;
mod adapter_signal_row;
mod all_radios_row;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{
            logged_failure_task, own_bus_snapshot_subscription, snapshot_subscription,
        },
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::Section,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_system_commands::network_connectivity::network_manager_activations::{
    toggle_wifi_adapter, toggle_wifi_radio,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    network_connectivity::{
        icmp_gateway_latency::GatewayLatencies,
        wifi_connection::{Wifi, WifiAdapter, WifiAdapterDetails, WifiDetails},
    },
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::subscribed_snapshot::SubscribedSnapshot,
    panel_menus::{
        menu_routing::PanelMenusMessage, network_menu::interface_group_titles::AttachmentTitles,
    },
};

pub const ADAPTER_TITLES: AttachmentTitles = AttachmentTitles {
    built_in: "Wi-Fi",
    usb: "USB Wi-Fi",
};

#[derive(Debug)]
pub enum WifiAdaptersMessage {
    Snapshot(SnapshotDelivery<Wifi>),
    DetailsFetched(Box<SnapshotDelivery<WifiDetails>>),
    GatewayLatencies(SnapshotDelivery<GatewayLatencies>),
}

#[derive(Debug, Clone)]
pub enum WifiAdaptersInteraction {
    ToggleAdapter(String),
    ToggleAllRadios,
}

#[derive(Default)]
pub struct WifiAdaptersGroup {
    wifi: SubscribedSnapshot<Wifi>,
    wifi_details: SubscribedSnapshot<WifiDetails>,
    gateway_latencies: SubscribedSnapshot<GatewayLatencies>,
}

pub(super) fn details_card_sources(_: &Config) -> Subscription<PanelMenusMessage> {
    own_bus_snapshot_subscription::<WifiDetails, ()>((), |buses, ()| buses)
        .map(|delivery| WifiAdaptersMessage::DetailsFetched(Box::new(delivery)))
        .map(PanelMenusMessage::from)
}

impl WifiAdaptersGroup {
    pub fn subscription(&self, buses: &DesktopBuses) -> Subscription<WifiAdaptersMessage> {
        snapshot_subscription::<Wifi>(buses.clone()).map(WifiAdaptersMessage::Snapshot)
    }

    pub fn update(
        &mut self,
        message: WifiAdaptersMessage,
        clock: Clock,
    ) -> Task<WifiAdaptersMessage> {
        match message {
            WifiAdaptersMessage::Snapshot(delivery) => {
                self.wifi.receive(delivery, clock);
            }
            WifiAdaptersMessage::DetailsFetched(fetched) => {
                self.wifi_details.receive(*fetched, clock);
            }
            WifiAdaptersMessage::GatewayLatencies(delivery) => {
                self.gateway_latencies.receive(delivery, clock);
            }
        }
        Task::none()
    }

    pub fn interact(&mut self, interaction: WifiAdaptersInteraction) -> Task<WifiAdaptersMessage> {
        match interaction {
            WifiAdaptersInteraction::ToggleAdapter(adapter_device) => logged_failure_task(
                format!("toggle Wi-Fi adapter {adapter_device}"),
                async move { toggle_wifi_adapter(&adapter_device).await },
            ),
            WifiAdaptersInteraction::ToggleAllRadios => {
                logged_failure_task("toggle all Wi-Fi radios".to_owned(), toggle_wifi_radio())
            }
        }
    }

    fn adapter_detail_sections(
        &self,
        adapter_device: &str,
        describe_adapter: impl Fn(&WifiAdapterDetails) -> Vec<Section>,
    ) -> Vec<Section> {
        self.wifi_details.sections_described_by(|details| {
            details
                .adapters
                .iter()
                .find(|adapter_details| adapter_details.device == adapter_device)
                .map(&describe_adapter)
                .unwrap_or_default()
        })
    }
}

#[derive(Clone, Copy)]
pub struct WifiAdapterNode<'model> {
    pub wifi_adapters: &'model WifiAdaptersGroup,
    pub wifi: &'model Wifi,
    pub adapter: &'model WifiAdapter,
    pub position: usize,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> WifiAdapterNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::WifiAdapters,
            self.adapter.device.clone(),
        )
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        ADAPTER_TITLES
            .group_titles(self.wifi.adapters.iter().map(|adapter| adapter.attachment))
            .into_iter()
            .nth(self.position)
            .expect("every listed Wi-Fi adapter has a group title")
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::instance(
            self.identity(),
            self.title(),
            self.wifi_adapters
                .adapter_signal_row(self.adapter, self.wifi.radio_power)
                .with_headline_glyph(Phosphor::Broadcast(Weight::Regular).into()),
        )
    }
}

impl<'model> PanelNode<'model> for WifiAdapterNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let wifi_adapters = self.wifi_adapters;
        let adapter = self.adapter;
        let radio_power = self.wifi.radio_power;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        [wifi_adapters.adapter_signal_row(adapter, radio_power)]
            .into_iter()
            .map(|indicator| Box::new(AdapterSignalRow { group, indicator }) as BoxedNode<'model>)
            .chain(
                wifi_adapters
                    .adapter_connection_rows(adapter, radio_power)
                    .into_iter()
                    .map(|adapter_item| {
                        adapter_item.with_section_source::<WifiDetails>(details_card_sources)
                    })
                    .into_iter()
                    .map(|indicator| {
                        Box::new(AdapterConnectionRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                wifi_adapters
                    .adapter_address_rows(adapter)
                    .into_iter()
                    .map(|adapter_item| {
                        adapter_item.with_section_source::<WifiDetails>(details_card_sources)
                    })
                    .into_iter()
                    .map(|indicator| {
                        Box::new(AdapterAddressRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                wifi_adapters
                    .adapter_dns_rows(adapter)
                    .into_iter()
                    .map(|adapter_item| {
                        adapter_item.with_section_source::<WifiDetails>(details_card_sources)
                    })
                    .into_iter()
                    .map(|indicator| {
                        Box::new(AdapterDnsRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                [wifi_adapters
                    .all_radios_row(radio_power)
                    .with_section_source::<WifiDetails>(details_card_sources)]
                .into_iter()
                .map(|indicator| Box::new(AllRadiosRow { group, indicator }) as BoxedNode<'model>),
            )
            .chain([Box::new(SourceNode {
                key: NodeKey::Source {
                    owner: Box::new(self.key()),
                    source: GatewayLatencies::NAME,
                },
                liveness: Liveness::Pinned,
                subscribe: || {
                    own_bus_snapshot_subscription::<GatewayLatencies, ()>((), |buses, ()| buses)
                        .map(WifiAdaptersMessage::GatewayLatencies)
                        .map(PanelMenusMessage::from)
                },
            }) as BoxedNode<'model>])
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}

impl WifiAdaptersGroup {
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
    ) -> Vec<BoxedNode<'model>> {
        let Some(wifi) = self.wifi.get() else {
            return Vec::new();
        };
        wifi.adapters
            .iter()
            .enumerate()
            .map(|(position, adapter)| {
                Box::new(WifiAdapterNode {
                    wifi_adapters: self,
                    wifi,
                    adapter,
                    position,
                    config,
                    node_states,
                }) as BoxedNode<'model>
            })
            .collect()
    }
}
