use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::{self, Display, Formatter},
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
    notification_toasts::membership_changes::MemberBaseline,
};
use sottomano_system_readings::{
    Source,
    gamepad_steer_properties::ConnectedControllersSource,
    network_connectivity::bluez_bluetooth::{Bluetooth, BluetoothSource},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
    systemd_units_journal::journal_device_kernel_errors::{
        DeviceKernelErrors, DeviceKernelErrorsSource,
    },
};
use sottomano_toml_config::Config;

use self::{
    adapter_radio::adapter_naming,
    bluetooth_adapter::{BluetoothAdapterGroup, BluetoothAdapterMessage, BluetoothReadings},
    peripheral_notices::{connected_peripherals, peripheral_notices},
    reconnect_churn_counting::ReconnectHistory,
};

mod adapter_power;
mod adapter_radio;
pub mod bluetooth_adapter;
mod connected_device;
mod peripheral_labels;
mod peripheral_notices;
mod reconnect_churn_counting;

pub struct BluetoothAdapters {
    pub discovery: LatestSourceValue<BluetoothSource>,
    pub reconnects: ReconnectHistory,
    pub kernel_errors: LatestSourceValue<DeviceKernelErrorsSource>,
    pub adapters: BTreeMap<String, BluetoothAdapterGroup>,
    pub restored: RestoredStates,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum BluetoothAdaptersMessage {
    Discovered(Box<Result<Bluetooth, <BluetoothSource as Source>::SourceError>>),
    KernelErrors(Result<DeviceKernelErrors, <DeviceKernelErrorsSource as Source>::SourceError>),
    Instance(String, BluetoothAdapterMessage),
    Shared(NodeStateMessage),
}

impl Default for BluetoothAdapters {
    fn default() -> Self {
        Self {
            system_bus: BusLink::Connecting,
            discovery: LatestSourceValue::default(),
            reconnects: ReconnectHistory::default(),
            kernel_errors: LatestSourceValue::default(),
            adapters: BTreeMap::new(),
            restored: RestoredStates::Unrestored,
        }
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
        connected_controllers: &LatestSourceValue<ConnectedControllersSource>,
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
                            BluetoothReadings {
                                connected_controllers,
                                reconnects: &self.reconnects,
                                kernel_errors: &self.kernel_errors,
                                discovery: &self.discovery,
                            },
                            config,
                            clock,
                        ),
                    )
                })
                .collect(),
        )
    }

    fn forwarded_to_instances(
        &mut self,
        shared: &NodeStateMessage,
        connected_controllers: &LatestSourceValue<ConnectedControllersSource>,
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
                            BluetoothReadings {
                                connected_controllers,
                                reconnects: &self.reconnects,
                                kernel_errors: &self.kernel_errors,
                                discovery: &self.discovery,
                            },
                            config,
                            clock,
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
        let mut previous = take(&mut self.adapters);
        self.adapters = bluetooth
            .adapters
            .iter()
            .map(|adapter| {
                let mut group = previous
                    .remove(&adapter.controller_name)
                    .unwrap_or_else(|| {
                        BluetoothAdapterGroup::new(
                            adapter.clone(),
                            adapter_naming(bluetooth, adapter),
                            &self.system_bus,
                        )
                    });
                group.renew(adapter.clone(), adapter_naming(bluetooth, adapter));
                (adapter.controller_name.clone(), group)
            })
            .collect();
    }

    fn adapter_input<'node>(
        &'node self,
        connected_controllers: &'node LatestSourceValue<ConnectedControllersSource>,
    ) -> BluetoothReadings<'node> {
        BluetoothReadings {
            connected_controllers,
            reconnects: &self.reconnects,
            kernel_errors: &self.kernel_errors,
            discovery: &self.discovery,
        }
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        connected_controllers: &'node LatestSourceValue<ConnectedControllersSource>,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, BluetoothAdaptersMessage>> {
        self.adapters
            .iter()
            .map(|(controller_name, instance)| {
                let instance_key = controller_name.clone();
                CascadeGroup::with_rows_when_open(
                    instance.state.key.clone(),
                    instance.view(
                        config,
                        clock,
                        DrawPlacement::GroupRow(layout),
                        self.adapter_input(connected_controllers),
                    ),
                    open_submenus,
                    || {
                        instance.rows_view(
                            config,
                            clock,
                            layout,
                            self.adapter_input(connected_controllers),
                        )
                    },
                )
                .map(move |message| {
                    BluetoothAdaptersMessage::Instance(instance_key.clone(), message)
                })
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        connected_controllers: &LatestSourceValue<ConnectedControllersSource>,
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
            Some(adapter) => adapter.card(
                row,
                config,
                clock,
                self.adapter_input(connected_controllers),
            ),
            None => CardOffer::NoCard,
        }
    }
}

impl Index<String> for BluetoothAdapters {
    type Output = BluetoothAdapterGroup;

    fn index(&self, controller_name: String) -> &Self::Output {
        &self.adapters[&controller_name]
    }
}

impl Display for BluetoothAdapters {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::BluetoothAdapters.title())
    }
}

impl PanelNode for BluetoothAdapters {
    type ChildKey = String;
    type Child = BluetoothAdapterGroup;
    type ChildMessage = BluetoothAdapterMessage;
    type ChildInput<'parent> = BluetoothReadings<'parent>;
    type Message = BluetoothAdaptersMessage;
}

impl BluetoothAdapters {
    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        connected_controllers: &'node LatestSourceValue<ConnectedControllersSource>,
    ) -> Element<'node, BluetoothAdaptersMessage> {
        let adapter_input = self.adapter_input(connected_controllers);
        let instance_views = self.adapters.iter().map(|(controller_name, adapter)| {
            adapter
                .view(
                    config,
                    clock,
                    match placement {
                        DrawPlacement::IndicatorRow(layout) => DrawPlacement::GroupRow(layout),
                        DrawPlacement::GroupRow(_)
                        | DrawPlacement::PanelItem
                        | DrawPlacement::Handle(_) => placement,
                    },
                    adapter_input,
                )
                .map(move |message| {
                    BluetoothAdaptersMessage::Instance(controller_name.clone(), message)
                })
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
        message: BluetoothAdaptersMessage,
        connected_controllers: &LatestSourceValue<ConnectedControllersSource>,
        config: &Config,
        clock: Clock,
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
                    connected_controllers,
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
            BluetoothAdaptersMessage::KernelErrors(outcome) => {
                self.kernel_errors.receive(outcome, clock);
                self.reconcile();
                NodeAction::None
            }
            BluetoothAdaptersMessage::Instance(controller_name, message) => {
                let Some(adapter) = self.adapters.get_mut(&controller_name) else {
                    return NodeAction::None;
                };
                instance_action(
                    &controller_name,
                    adapter.update(
                        message,
                        BluetoothReadings {
                            connected_controllers,
                            reconnects: &self.reconnects,
                            kernel_errors: &self.kernel_errors,
                            discovery: &self.discovery,
                        },
                        config,
                        clock,
                    ),
                )
            }
            BluetoothAdaptersMessage::Shared(shared) => {
                self.system_bus.adopt(&shared);

                self.restored.update(&shared);
                self.forwarded_to_instances(&shared, connected_controllers, config, clock)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<BluetoothAdaptersMessage> {
        Subscription::batch([
            self.system_bus
                .subscription(|system_bus| source_subscription(BluetoothSource { system_bus }))
                .map(|delivery| BluetoothAdaptersMessage::Discovered(Box::new(delivery))),
            source_subscription(DeviceKernelErrorsSource)
                .map(BluetoothAdaptersMessage::KernelErrors),
        ])
    }
}
