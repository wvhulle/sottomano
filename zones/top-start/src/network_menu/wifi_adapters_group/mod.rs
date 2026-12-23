use std::{
    collections::{BTreeMap, BTreeSet},
    iter::once,
    mem::take,
    sync::Arc,
};

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::{background_work::pushed_subscription, clock::Clock},
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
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
mod wifi_adapter_rows;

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
    Discovered(Result<Arc<Wifi>, <WifiSource as Source>::SourceError>),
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
                            (),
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
                        .update(WifiAdapterMessage::State(shared.clone()), config, clock, ())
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
    ) -> Vec<CascadeGroup<'node, WifiAdaptersMessage>> {
        self.adapters
            .iter()
            .map(|(device, instance)| {
                let instance_key = device.clone();
                CascadeGroup {
                    identity: instance.state.identity.clone(),
                    header: instance.view(
                        config,
                        clock,
                        DrawPlacement::MenuHeader(layout),
                        self.adapter_readings(gateways),
                        (),
                    ),
                    rows: instance.rows_view(
                        self.adapter_readings(gateways),
                        config,
                        clock,
                        layout,
                    ),
                }
                .map(move |message| WifiAdaptersMessage::Instance(instance_key.clone(), message))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        gateways: GatewayReadings<'_>,
        config: &Config,
        identity: &IndicatorGroupIdentity,
        row: &NodeName,
        clock: Clock,
    ) -> Option<HoverCard> {
        self.adapters
            .values()
            .find(|adapter| adapter.state.identity == *identity)
            .and_then(|adapter| adapter.card(self.adapter_readings(gateways), config, row, clock))
    }
}

impl PanelNode for WifiAdapters {
    type Message = WifiAdaptersMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = GatewayReadings<'parent>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        gateways: Self::ParentState<'node>,
    ) -> Element<'node, WifiAdaptersMessage> {
        let instance_views = self.adapters.iter().map(|(device, instance)| {
            instance
                .view(
                    config,
                    clock,
                    match placement {
                        DrawPlacement::MenuRow(layout) => DrawPlacement::MenuHeader(layout),
                        DrawPlacement::MenuHeader(_)
                        | DrawPlacement::PanelItem
                        | DrawPlacement::Handle(_) => placement,
                    },
                    self.adapter_readings(gateways),
                    (),
                )
                .map(move |message| WifiAdaptersMessage::Instance(device.clone(), message))
        });
        match placement {
            DrawPlacement::MenuRow(_) | DrawPlacement::MenuHeader(_) => {
                Column::with_children(instance_views).into()
            }
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                Row::with_children(instance_views).into()
            }
        }
    }

    fn update(
        &mut self,
        message: WifiAdaptersMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<WifiAdaptersMessage> {
        match message {
            WifiAdaptersMessage::Discovered(delivery) => {
                self.discovery.receive_pushed(delivery);
                let kept_devices: BTreeSet<String> = self.adapters.keys().cloned().collect();
                self.reconcile();
                self.restored_instances(|device| !kept_devices.contains(device), config, clock)
            }
            WifiAdaptersMessage::Instance(device, message) => {
                let Some(adapter) = self.adapters.get_mut(&device) else {
                    return NodeAction::None;
                };
                adapter
                    .update(message, config, clock, ())
                    .map(move |message| WifiAdaptersMessage::Instance(device.clone(), message))
            }
            WifiAdaptersMessage::Shared(shared) => {
                self.system_bus.adopt(&shared);

                self.restored.update(&shared);
                self.forwarded_to_instances(&shared, config, clock)
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<WifiAdaptersMessage> {
        Subscription::batch(
            once(
                self.system_bus
                    .subscription(|system_bus| pushed_subscription(WifiSource { system_bus }))
                    .map(WifiAdaptersMessage::Discovered),
            )
            .chain(self.adapters.iter().map(|(device, adapter)| {
                adapter
                    .subscription(config, ())
                    .with(device.clone())
                    .map(|(device, message)| WifiAdaptersMessage::Instance(device, message))
            })),
        )
    }
}
