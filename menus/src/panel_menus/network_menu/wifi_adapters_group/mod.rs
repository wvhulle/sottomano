use sottomano_system_readings::SnapshotSource;

use self::{
    adapter_address::AdapterAddress, adapter_connection::AdapterConnection,
    adapter_dns::AdapterDns, adapter_signal::AdapterSignal, all_radios::AllWifiRadios,
};
use super::interface_address_sections::AddressFamily;
use crate::group_indicators::{
    indicator_drawing::NodeIcon,
    panel_node::{
        ErasedGroup, ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode, SharedSource,
    },
};

mod adapter_address;
mod adapter_connection;
mod adapter_dns;
mod adapter_signal;
mod all_radios;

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
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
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

pub(super) fn details_card_sources() -> Subscription<PanelMenusMessage> {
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

    pub(super) fn adapter_detail_sections(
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

pub struct WifiAdapterCard<'model> {
    pub wifi_adapters: &'model WifiAdaptersGroup,
    pub wifi: &'model Wifi,
    pub adapter: &'model WifiAdapter,
    pub position: usize,
}

impl<'model> PanelNode<'model> for WifiAdapterCard<'model> {
    type Message = WifiAdaptersMessage;
    type Interaction = WifiAdaptersInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        ADAPTER_TITLES
            .group_titles(self.wifi.adapters.iter().map(|adapter| adapter.attachment))
            .swap_remove(self.position)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Broadcast(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let wifi_adapters = self.wifi_adapters;
        let wifi = self.wifi;
        let adapter = self.adapter;
        vec![
            ErasedIndicator(AdapterSignal {
                wifi_adapters,
                wifi,
                adapter,
            })
            .into(),
            ErasedIndicator(AdapterConnection {
                wifi_adapters,
                wifi,
                adapter,
            })
            .into(),
            ErasedIndicator(AdapterAddress {
                wifi_adapters,
                adapter,
                family: AddressFamily::Ipv4,
            })
            .into(),
            ErasedIndicator(AdapterAddress {
                wifi_adapters,
                adapter,
                family: AddressFamily::Ipv6,
            })
            .into(),
            ErasedIndicator(AdapterDns {
                wifi_adapters,
                adapter,
            })
            .into(),
            ErasedIndicator(AllWifiRadios {
                wifi_adapters,
                wifi,
            })
            .into(),
            SharedSource::listed(GatewayLatencies::NAME, gateway_latency_sources),
        ]
    }
}

impl<'model> IndicatorGroup<'model> for WifiAdapterCard<'model> {
    type Headline = ErasedIndicator<AdapterSignal<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::WifiAdapters,
            self.adapter.device.clone(),
        )
    }

    fn headline(&self) -> ErasedIndicator<AdapterSignal<'model>> {
        ErasedIndicator(AdapterSignal {
            wifi_adapters: self.wifi_adapters,
            wifi: self.wifi,
            adapter: self.adapter,
        })
    }
}

fn gateway_latency_sources() -> Subscription<PanelMenusMessage> {
    own_bus_snapshot_subscription::<GatewayLatencies, ()>((), |buses, ()| buses)
        .map(WifiAdaptersMessage::GatewayLatencies)
        .map(PanelMenusMessage::from)
}

impl WifiAdaptersGroup {
    #[must_use]
    pub fn group_nodes(&self) -> Vec<ErasedNode<'_>> {
        let Some(wifi) = self.wifi.get() else {
            return Vec::new();
        };
        wifi.adapters
            .iter()
            .enumerate()
            .map(|(position, adapter)| {
                ErasedGroup(WifiAdapterCard {
                    wifi_adapters: self,
                    wifi,
                    adapter,
                    position,
                })
                .into()
            })
            .collect()
    }
}
