use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::{self, Display, Formatter},
    iter::once,
    mem::take,
    ops::Index,
};

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, RestoredStates,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    menu_handles::node_key::NodeKey,
};
use sottomano_system_readings::{
    Source,
    network_connectivity::wifi_connection::{Wifi, WifiSource},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::wifi_adapter::{WifiAdapterGroup, WifiAdapterMessage, WifiAdapterReadings};
use super::{
    interface_address_sections::GatewayReadings, interface_group_titles::AttachmentTitles,
};

mod adapter_address;
mod adapter_connection;
mod adapter_dns;
mod adapter_signal;
mod all_radios;
pub mod wifi_adapter;

pub const ADAPTER_TITLES: AttachmentTitles = AttachmentTitles {
    built_in: "Wi-Fi",
    usb: "USB Wi-Fi",
};

pub struct WifiAdapters {
    pub discovery: LatestSourceValue<WifiSource>,
    pub adapters: BTreeMap<String, WifiAdapterGroup>,
    pub restored: RestoredStates,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum WifiAdaptersMessage {
    Discovered(Result<Wifi, <WifiSource as Source>::SourceError>),
    Instance(String, WifiAdapterMessage),
    Shared(NodeStateMessage),
}

impl Default for WifiAdapters {
    fn default() -> Self {
        Self {
            system_bus: BusLink::Connecting,
            discovery: LatestSourceValue::default(),
            adapters: BTreeMap::new(),
            restored: RestoredStates::Unrestored,
        }
    }
}

impl WifiAdapters {
    fn restored_instances(
        &mut self,
        restoring: impl Fn(&str) -> bool,
        gateways: GatewayReadings<'_>,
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
                            WifiAdapterReadings {
                                discovery: &self.discovery,
                                gateways,
                            },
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
        gateways: GatewayReadings<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<WifiAdaptersMessage> {
        NodeAction::Batch(
            self.adapters
                .iter_mut()
                .map(|(device, adapter)| {
                    let device = device.clone();
                    adapter
                        .update(
                            WifiAdapterMessage::State(shared.clone()),
                            WifiAdapterReadings {
                                discovery: &self.discovery,
                                gateways,
                            },
                            config,
                            clock,
                        )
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
        let mut previous = take(&mut self.adapters);
        self.adapters = wifi
            .adapters
            .iter()
            .zip(names)
            .map(|(adapter, name)| {
                let group = match previous.remove(&adapter.device) {
                    Some(mut kept) => {
                        kept.name = name;
                        kept.adapter = adapter.clone();
                        kept.radio_power = wifi.radio_power;
                        kept
                    }
                    None => WifiAdapterGroup::new(
                        name,
                        adapter.clone(),
                        wifi.radio_power,
                        &self.system_bus,
                    ),
                };
                (adapter.device.clone(), group)
            })
            .collect();
    }

    fn adapter_readings<'node>(
        &'node self,
        gateways: GatewayReadings<'node>,
    ) -> WifiAdapterReadings<'node> {
        WifiAdapterReadings {
            discovery: &self.discovery,
            gateways,
        }
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        gateways: GatewayReadings<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, WifiAdaptersMessage>> {
        self.adapters
            .iter()
            .map(|(device, instance)| {
                let instance_key = device.clone();
                CascadeGroup::with_rows_when_open(
                    instance.state.key.clone(),
                    instance.view(
                        config,
                        clock,
                        DrawPlacement::GroupRow(layout),
                        self.adapter_readings(gateways),
                    ),
                    open_submenus,
                    || instance.rows_view(self.adapter_readings(gateways), config, clock, layout),
                )
                .map(move |message| WifiAdaptersMessage::Instance(instance_key.clone(), message))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        gateways: GatewayReadings<'_>,
        group_key: &IndicatorGroupKey,
        row: &NodeName,
        config: &Config,
        clock: Clock,
    ) -> CardOffer {
        match self
            .adapters
            .values()
            .find(|adapter| adapter.state.key == *group_key)
        {
            Some(adapter) => adapter.card(self.adapter_readings(gateways), row, config, clock),
            None => CardOffer::NoCard,
        }
    }
}

impl Index<String> for WifiAdapters {
    type Output = WifiAdapterGroup;

    fn index(&self, instance_key: String) -> &Self::Output {
        &self.adapters[&instance_key]
    }
}

impl Display for WifiAdapters {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::WifiAdapters.title())
    }
}

impl PanelNode for WifiAdapters {
    type ChildKey = String;
    type Child = WifiAdapterGroup;
    type ChildMessage = WifiAdapterMessage;
    type ChildInput<'parent> = WifiAdapterReadings<'parent>;
    type Message = WifiAdaptersMessage;

    fn child_keys(&self) -> impl Iterator<Item = String> {
        self.adapters.keys().cloned()
    }
}

impl WifiAdapters {
    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        gateways: GatewayReadings<'node>,
    ) -> Element<'node, WifiAdaptersMessage> {
        let instance_views = self.adapters.iter().map(|(device, instance)| {
            instance
                .view(
                    config,
                    clock,
                    match placement {
                        DrawPlacement::IndicatorRow(layout) => DrawPlacement::GroupRow(layout),
                        DrawPlacement::GroupRow(_)
                        | DrawPlacement::PanelItem
                        | DrawPlacement::Handle(_) => placement,
                    },
                    self.adapter_readings(gateways),
                )
                .map(move |message| WifiAdaptersMessage::Instance(device.clone(), message))
        });
        match placement {
            DrawPlacement::IndicatorRow(_) | DrawPlacement::GroupRow(_) => {
                Column::with_children(instance_views).into()
            }
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                Row::with_children(instance_views).into()
            }
        }
    }

    pub fn update(
        &mut self,
        message: WifiAdaptersMessage,
        gateways: GatewayReadings<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<WifiAdaptersMessage> {
        match message {
            WifiAdaptersMessage::Discovered(delivery) => {
                self.discovery.receive(delivery, clock);
                let kept_devices: BTreeSet<String> = self.adapters.keys().cloned().collect();
                self.reconcile();
                self.restored_instances(
                    |device| !kept_devices.contains(device),
                    gateways,
                    config,
                    clock,
                )
            }
            WifiAdaptersMessage::Instance(device, message) => {
                let Some(adapter) = self.adapters.get_mut(&device) else {
                    return NodeAction::None;
                };
                adapter
                    .update(
                        message,
                        WifiAdapterReadings {
                            discovery: &self.discovery,
                            gateways,
                        },
                        config,
                        clock,
                    )
                    .map(move |message| WifiAdaptersMessage::Instance(device.clone(), message))
            }
            WifiAdaptersMessage::Shared(shared) => {
                self.system_bus.adopt(&shared);

                self.restored.update(&shared);
                self.forwarded_to_instances(&shared, gateways, config, clock)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<WifiAdaptersMessage> {
        Subscription::batch(
            once(
                self.system_bus
                    .subscription(|system_bus| source_subscription(WifiSource { system_bus }))
                    .map(WifiAdaptersMessage::Discovered),
            )
            .chain(self.adapters.iter().map(|(device, adapter)| {
                adapter
                    .subscription()
                    .with(device.clone())
                    .map(|(device, message)| WifiAdaptersMessage::Instance(device, message))
            })),
        )
    }
}
