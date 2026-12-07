use std::{
    collections::{BTreeMap, BTreeSet},
    iter::once,
    mem::take,
};

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
};
use sottomano_system_readings::{
    SnapshotDelivery, network_connectivity::wifi_connection::Wifi,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::wifi_adapter::{WifiAdapterGroup, WifiAdapterMessage};
use super::{discovery_freshness::DiscoveryFreshness, interface_group_titles::AttachmentTitles};
use crate::group_indicators::{
    node_tree::{
        BusLink, CascadeGroup, NodeAction, NodeCard, NodeFeed, NodePlace, NodeStateMessage,
        PanelNode, RestoredStates,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

mod adapter_address;
mod adapter_connection;
mod adapter_dns;
mod adapter_signal;
mod all_radios;
pub mod wifi_adapter;
mod wifi_adapter_rows;

pub const ADAPTER_TITLES: AttachmentTitles = AttachmentTitles {
    built_in: "Wi-Fi",
    usb: "USB Wi-Fi",
};

pub struct WifiAdapters {
    pub discovery: SubscribedSnapshot<Wifi>,
    pub adapters: BTreeMap<String, WifiAdapterGroup>,
    pub restored: RestoredStates,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum WifiAdaptersMessage {
    Discovered(SnapshotDelivery<Wifi>),
    Instance(String, WifiAdapterMessage),
    Shared(NodeStateMessage),
}

impl Default for WifiAdapters {
    fn default() -> Self {
        Self {
            system_bus: BusLink::Disconnected,
            discovery: SubscribedSnapshot::default(),
            adapters: BTreeMap::new(),
            restored: RestoredStates::Unrestored,
        }
    }
}

impl WifiAdapters {
    fn restored_instances(
        &mut self,
        restoring: impl Fn(&str) -> bool,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<WifiAdaptersMessage> {
        let RestoredStates::Restored(stored) = &self.restored else {
            return NodeAction::None;
        };
        NodeAction::Batch(
            self.adapters
                .iter_mut()
                .filter(|(device, _)| restoring(device))
                .map(|(device, adapter)| {
                    let device = device.clone();
                    adapter
                        .update(
                            WifiAdapterMessage::State(NodeStateMessage::Restore(stored.clone())),
                            config,
                            clock,
                        )
                        .map(move |message| WifiAdaptersMessage::Instance(device.clone(), message))
                })
                .collect(),
        )
    }

    fn forwarded_to_instances(
        &mut self,
        shared: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<WifiAdaptersMessage> {
        NodeAction::Batch(
            self.adapters
                .iter_mut()
                .map(|(device, adapter)| {
                    let device = device.clone();
                    adapter
                        .update(WifiAdapterMessage::State(shared.clone()), config, clock)
                        .map(move |message| WifiAdaptersMessage::Instance(device.clone(), message))
                })
                .collect(),
        )
    }

    fn reconcile(&mut self) {
        let Some(wifi) = self.discovery.get() else {
            self.adapters.clear();
            return;
        };
        let names =
            ADAPTER_TITLES.group_titles(wifi.adapters.iter().map(|adapter| adapter.attachment));
        let freshness = DiscoveryFreshness::from(&self.discovery);
        let mut previous = take(&mut self.adapters);
        self.adapters = wifi
            .adapters
            .iter()
            .zip(names)
            .map(|(adapter, name)| {
                let group = match previous.remove(&adapter.device) {
                    Some(mut kept) => {
                        kept.name = name;
                        kept.readings.adapter = adapter.clone();
                        kept.readings.radio_power = wifi.radio_power;
                        kept.readings.freshness = freshness;
                        kept
                    }
                    None => WifiAdapterGroup::new(
                        name,
                        adapter.clone(),
                        wifi.radio_power,
                        freshness,
                        self.system_bus.clone(),
                    ),
                };
                (adapter.device.clone(), group)
            })
            .collect();
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<CascadeGroup<'node, WifiAdaptersMessage>> {
        self.adapters
            .iter()
            .map(|(device, instance)| {
                let instance_key = device.clone();
                CascadeGroup {
                    identity: instance.state.identity.clone(),
                    header: instance.view(config, clock, NodePlace::MenuHeader(layout)),
                    rows: instance.rows_view(config, clock, layout),
                }
                .map(move |message| WifiAdaptersMessage::Instance(instance_key.clone(), message))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        config: &Config,
        identity: &IndicatorGroupIdentity,
        row: &NodeName,
    ) -> NodeCard {
        self.adapters
            .values()
            .find(|adapter| adapter.state.identity == *identity)
            .map_or_else(
                || NodeCard {
                    sections: Vec::new(),
                    press_actions: Vec::new(),
                },
                |adapter| adapter.card(config, row),
            )
    }
}

impl PanelNode for WifiAdapters {
    type Message = WifiAdaptersMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, WifiAdaptersMessage> {
        let instance_views = self.adapters.iter().map(|(device, instance)| {
            instance
                .view(
                    config,
                    clock,
                    match place {
                        NodePlace::MenuRow(layout) => NodePlace::MenuHeader(layout),
                        NodePlace::MenuHeader(_) | NodePlace::PanelItem | NodePlace::Handle(_) => {
                            place
                        }
                    },
                )
                .map(move |message| WifiAdaptersMessage::Instance(device.clone(), message))
        });
        match place {
            NodePlace::MenuRow(_) | NodePlace::MenuHeader(_) => {
                Column::with_children(instance_views).into()
            }
            NodePlace::PanelItem | NodePlace::Handle(_) => {
                Row::with_children(instance_views).into()
            }
        }
    }

    fn update(
        &mut self,
        message: WifiAdaptersMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<WifiAdaptersMessage> {
        match message {
            WifiAdaptersMessage::Discovered(delivery) => {
                self.discovery.receive(delivery, clock);
                let kept_devices: BTreeSet<String> = self.adapters.keys().cloned().collect();
                self.reconcile();
                self.restored_instances(|device| !kept_devices.contains(device), config, clock)
            }
            WifiAdaptersMessage::Instance(device, message) => {
                let Some(adapter) = self.adapters.get_mut(&device) else {
                    return NodeAction::None;
                };
                adapter
                    .update(message, config, clock)
                    .map(move |message| WifiAdaptersMessage::Instance(device.clone(), message))
            }
            WifiAdaptersMessage::Shared(shared) => {
                self.system_bus.adopt(&shared);

                self.restored.update(&shared);
                self.forwarded_to_instances(&shared, config, clock)
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<WifiAdaptersMessage> {
        Subscription::batch(
            once(
                NodeFeed::on_bus::<Wifi, _>(
                    &self.system_bus,
                    |bus, ()| bus,
                    WifiAdaptersMessage::Discovered,
                )
                .subscription(),
            )
            .chain(self.adapters.iter().map(|(device, adapter)| {
                adapter
                    .subscription(config)
                    .with(device.clone())
                    .map(|(device, message)| WifiAdaptersMessage::Instance(device, message))
            })),
        )
    }
}
