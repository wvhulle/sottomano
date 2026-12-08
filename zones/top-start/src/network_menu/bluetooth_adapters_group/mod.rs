use std::{
    collections::{BTreeMap, BTreeSet},
    mem::take,
};

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::{
    gamepad_roster::GamepadRoster,
    group_indicators::{
        node_tree::{
            BusLink, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode,
            RestoredStates,
        },
        subscribed_snapshot::SubscribedSnapshot,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
    notification_toasts::membership_changes::MemberBaseline,
};
use sottomano_system_readings::{
    SnapshotFetch,
    network_connectivity::bluez_bluetooth::{Bluetooth, BluetoothAdapter},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
    systemd_units_journal::journal_device_kernel_errors::{
        DeviceKernelError, device_kernel_error_windows,
    },
};
use sottomano_toml_config::Config;

use self::{
    adapter_radio::AdapterNaming,
    bluetooth_adapter::{
        BluetoothAdapterFromParent, BluetoothAdapterGroup, BluetoothAdapterMessage,
        BluetoothAdapterReadings,
    },
    peripheral_notices::{connected_peripherals, peripheral_notices},
    reconnect_churn_counting::ReconnectHistory,
};
use super::discovery_freshness::DiscoveryFreshness;

mod adapter_power;
mod adapter_radio;
pub mod bluetooth_adapter;
mod connected_device;
mod peripheral_notices;
mod reconnect_churn_counting;

pub struct BluetoothAdapters {
    pub discovery: SubscribedSnapshot<Bluetooth>,
    pub reconnects: ReconnectHistory,
    pub kernel_errors: Vec<DeviceKernelError>,
    pub adapters: BTreeMap<String, BluetoothAdapterGroup>,
    pub restored: RestoredStates,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum BluetoothAdaptersMessage {
    Discovered(Box<SnapshotFetch<Bluetooth>>),
    KernelErrors(Vec<DeviceKernelError>),
    Instance(String, BluetoothAdapterMessage),
    Shared(NodeStateMessage),
}

impl Default for BluetoothAdapters {
    fn default() -> Self {
        Self {
            system_bus: BusLink::Disconnected,
            discovery: SubscribedSnapshot::default(),
            reconnects: ReconnectHistory::default(),
            kernel_errors: Vec::new(),
            adapters: BTreeMap::new(),
            restored: RestoredStates::Unrestored,
        }
    }
}

fn adapter_naming(bluetooth: &Bluetooth, adapter: &BluetoothAdapter) -> AdapterNaming {
    if bluetooth.adapters.len() < 2 {
        return AdapterNaming::SoleAdapter;
    }
    let placement_label = adapter.placement.label().filter(|label| {
        bluetooth
            .adapters
            .iter()
            .filter(|sibling| sibling.placement.label() == Some(*label))
            .count()
            == 1
    });
    AdapterNaming::OneOfSeveral {
        label: placement_label.map_or_else(|| adapter.controller_name.clone(), str::to_owned),
    }
}

fn instance_action(
    controller_name: &str,
    action: NodeAction<BluetoothAdapterMessage>,
) -> NodeAction<BluetoothAdaptersMessage> {
    let controller_name = controller_name.to_owned();
    action.map(move |message| BluetoothAdaptersMessage::Instance(controller_name.clone(), message))
}

impl BluetoothAdapters {
    fn restored_instances(
        &mut self,
        restoring: impl Fn(&str) -> bool,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<BluetoothAdaptersMessage> {
        let RestoredStates::Restored(stored) = &self.restored else {
            return NodeAction::None;
        };
        NodeAction::Batch(
            self.adapters
                .iter_mut()
                .filter(|(controller_name, _)| restoring(controller_name))
                .map(|(controller_name, adapter)| {
                    instance_action(
                        controller_name,
                        adapter.update(
                            BluetoothAdapterMessage::State(NodeStateMessage::Restore(
                                stored.clone(),
                            )),
                            config,
                            clock,
                            (),
                        ),
                    )
                })
                .collect(),
        )
    }

    fn forwarded_to_instances(
        &mut self,
        shared: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<BluetoothAdaptersMessage> {
        NodeAction::Batch(
            self.adapters
                .iter_mut()
                .map(|(controller_name, adapter)| {
                    instance_action(
                        controller_name,
                        adapter.update(
                            BluetoothAdapterMessage::State(shared.clone()),
                            config,
                            clock,
                            (),
                        ),
                    )
                })
                .collect(),
        )
    }

    fn reconcile(&mut self) {
        let Some(bluetooth) = self.discovery.get() else {
            self.adapters.clear();
            return;
        };
        let freshness = DiscoveryFreshness::from(&self.discovery);
        let kernel_errors = &self.kernel_errors;
        let readings_of = |adapter: &BluetoothAdapter| BluetoothAdapterReadings {
            adapter: adapter.clone(),
            naming: adapter_naming(bluetooth, adapter),
            kernel_errors: kernel_errors.clone(),
            freshness,
        };
        let mut previous = take(&mut self.adapters);
        self.adapters = bluetooth
            .adapters
            .iter()
            .map(|adapter| {
                let mut group = previous
                    .remove(&adapter.controller_name)
                    .unwrap_or_else(|| BluetoothAdapterGroup::new(readings_of(adapter)));
                group.renew(readings_of(adapter));
                (adapter.controller_name.clone(), group)
            })
            .collect();
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        gamepad_roster: &'node GamepadRoster,
    ) -> Vec<CascadeGroup<'node, BluetoothAdaptersMessage>> {
        self.adapters
            .iter()
            .map(|(controller_name, instance)| {
                let instance_key = controller_name.clone();
                CascadeGroup {
                    identity: instance.state.identity.clone(),
                    header: instance.view(
                        config,
                        clock,
                        DrawPlacement::MenuHeader(layout),
                        BluetoothAdapterFromParent {
                            gamepad_roster,
                            reconnects: &self.reconnects,
                        },
                        (),
                    ),
                    rows: instance.rows_view(
                        config,
                        clock,
                        layout,
                        gamepad_roster,
                        &self.reconnects,
                    ),
                }
                .map(move |message| {
                    BluetoothAdaptersMessage::Instance(instance_key.clone(), message)
                })
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        config: &Config,
        clock: Clock,
        identity: &IndicatorGroupIdentity,
        row: &NodeName,
        gamepad_roster: &GamepadRoster,
    ) -> Option<HoverCard> {
        self.adapters
            .values()
            .find(|adapter| adapter.state.identity == *identity)
            .and_then(|adapter| adapter.card(config, clock, row, gamepad_roster, &self.reconnects))
    }
}

impl PanelNode for BluetoothAdapters {
    type Message = BluetoothAdaptersMessage;
    type FromParent<'parent> = &'parent GamepadRoster;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, BluetoothAdaptersMessage> {
        let adapter_input = BluetoothAdapterFromParent {
            gamepad_roster: from_parent,
            reconnects: &self.reconnects,
        };
        let instance_views = self.adapters.iter().map(|(controller_name, adapter)| {
            adapter
                .view(
                    config,
                    clock,
                    match placement {
                        DrawPlacement::MenuRow(layout) => DrawPlacement::MenuHeader(layout),
                        DrawPlacement::MenuHeader(_)
                        | DrawPlacement::PanelItem
                        | DrawPlacement::Handle(_) => placement,
                    },
                    adapter_input,
                    (),
                )
                .map(move |message| {
                    BluetoothAdaptersMessage::Instance(controller_name.clone(), message)
                })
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
        message: BluetoothAdaptersMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<BluetoothAdaptersMessage> {
        match message {
            BluetoothAdaptersMessage::Discovered(delivery) => {
                let baseline = match self.discovery.get() {
                    Some(bluetooth) => MemberBaseline::Delivered(connected_peripherals(bluetooth)),
                    None => MemberBaseline::Awaiting,
                };
                self.discovery.receive(*delivery, clock);
                let notices = match self.discovery.get() {
                    Some(bluetooth) => {
                        self.reconnects.observe(bluetooth, clock.utc());
                        peripheral_notices(
                            &baseline,
                            &connected_peripherals(bluetooth),
                            &config.panel_menus.network.bluetooth.sounds,
                        )
                    }
                    None => Vec::new(),
                };
                let kept_adapters: BTreeSet<String> = self.adapters.keys().cloned().collect();
                self.reconcile();
                let restored = self.restored_instances(
                    |controller_name| !kept_adapters.contains(controller_name),
                    config,
                    clock,
                );
                NodeAction::Batch(
                    notices
                        .into_iter()
                        .map(NodeAction::Notify)
                        .chain([restored])
                        .collect(),
                )
            }
            BluetoothAdaptersMessage::KernelErrors(kernel_errors) => {
                self.kernel_errors = kernel_errors;
                self.reconcile();
                NodeAction::None
            }
            BluetoothAdaptersMessage::Instance(controller_name, message) => {
                let Some(adapter) = self.adapters.get_mut(&controller_name) else {
                    return NodeAction::None;
                };
                instance_action(&controller_name, adapter.update(message, config, clock, ()))
            }
            BluetoothAdaptersMessage::Shared(shared) => {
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
    ) -> Subscription<BluetoothAdaptersMessage> {
        Subscription::batch(
            [
                self.system_bus
                    .snapshot_subscription::<Bluetooth>(|bus| bus)
                    .map(|delivery| BluetoothAdaptersMessage::Discovered(Box::new(delivery))),
                Subscription::run(device_kernel_error_windows)
                    .map(BluetoothAdaptersMessage::KernelErrors),
            ]
            .into_iter()
            .chain(self.adapters.iter().map(|(controller_name, adapter)| {
                adapter
                    .subscription(config, ())
                    .with(controller_name.clone())
                    .map(|(controller_name, message)| {
                        BluetoothAdaptersMessage::Instance(controller_name, message)
                    })
            })),
        )
    }
}
