use std::{
    collections::{BTreeMap, BTreeSet},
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
    background_runtime::{
        background_work::{push_polled_subscription, pushed_subscription},
        clock::Clock,
    },
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
    notification_toasts::membership_changes::MemberBaseline,
};
use sottomano_system_readings::{
    Source,
    gamepad_steer_properties::ConnectedControllersSource,
    network_connectivity::bluez_bluetooth::{Bluetooth, BluetoothAdapter, BluetoothSource},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
    systemd_units_journal::journal_device_kernel_errors::{
        DeviceKernelErrors, DeviceKernelErrorsSource,
    },
};
use sottomano_toml_config::Config;

use self::{
    adapter_radio::AdapterNaming,
    bluetooth_adapter::{
        BluetoothAdapterFromParent, BluetoothAdapterGroup, BluetoothAdapterMessage,
    },
    peripheral_notices::{connected_peripherals, peripheral_notices},
    reconnect_churn_counting::ReconnectHistory,
};

mod adapter_power;
mod adapter_radio;
pub mod bluetooth_adapter;
mod connected_device;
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
    Discovered(Box<Result<Arc<Bluetooth>, <BluetoothSource as Source>::SourceError>>),
    KernelErrors(
        Result<Arc<DeviceKernelErrors>, <DeviceKernelErrorsSource as Source>::SourceError>,
    ),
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
    ) -> BluetoothAdapterFromParent<'node> {
        BluetoothAdapterFromParent {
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
                        self.adapter_input(connected_controllers),
                        (),
                    ),
                    rows: instance.rows_view(
                        config,
                        clock,
                        layout,
                        self.adapter_input(connected_controllers),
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
        connected_controllers: &LatestSourceValue<ConnectedControllersSource>,
    ) -> Option<HoverCard> {
        self.adapters
            .values()
            .find(|adapter| adapter.state.identity == *identity)
            .and_then(|adapter| {
                adapter.card(
                    config,
                    clock,
                    row,
                    self.adapter_input(connected_controllers),
                )
            })
    }
}

impl PanelNode for BluetoothAdapters {
    type Message = BluetoothAdaptersMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<ConnectedControllersSource>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, BluetoothAdaptersMessage> {
        let adapter_input = self.adapter_input(from_parent);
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
                self.discovery.receive_push_polled(*delivery, clock);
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
            BluetoothAdaptersMessage::KernelErrors(outcome) => {
                self.kernel_errors.receive_pushed(outcome);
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
                    .subscription(|system_bus| {
                        push_polled_subscription(BluetoothSource { system_bus })
                    })
                    .map(|delivery| BluetoothAdaptersMessage::Discovered(Box::new(delivery))),
                pushed_subscription(DeviceKernelErrorsSource)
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
