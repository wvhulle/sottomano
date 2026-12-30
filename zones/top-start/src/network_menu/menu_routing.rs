use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    GroupNode, ListedGroup, Liveness, MenuNode, NodeAction, NodeStateMessage,
    panel_node::PanelNode, renew_groups, share_state_change,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::menu_group_keys::NetworkGroupKey,
};
use sottomano_system_readings::{
    Source,
    gamepad_steer_properties::ConnectedControllersSource,
    network_connectivity::{
        bluez_bluetooth::{Bluetooth, BluetoothSource},
        ethernet_connection::{Ethernet, EthernetSource},
        icmp_gateway_latency::{
            GatewayLatencies, GatewayLatenciesSource, RoutedGateways, RoutedGatewaysSource,
        },
        modem_manager_mobile::{MobileModems, MobileModemsSource},
        wifi_connection::{Wifi, WifiSource},
    },
    systemd_units_journal::journal_device_kernel_errors::{
        DeviceKernelErrors, DeviceKernelErrorsSource,
    },
};
use sottomano_toml_config::Config;

use super::{
    NetworkInput, NetworkMenu, bluetooth_adapters_group::BluetoothAdapterMessage,
    ethernet_ports_group::EthernetPortMessage, mobile_modems_group::MobileModemMessage,
    reachability_group::ReachabilityMessage, tailnet_group::TailnetMessage,
    vpn_tunnels_group::VpnTunnelsMessage, wifi_adapters_group::WifiAdapterMessage,
};
use crate::{
    TopStartZone,
    network_menu::{
        bluetooth_adapters_group::bluetooth_adapter::BluetoothAdapterGroup,
        ethernet_ports_group::ethernet_port::EthernetPortGroup,
        mobile_modems_group::mobile_modem::MobileModemGroup,
        wifi_adapters_group::wifi_adapter::WifiAdapterGroup,
    },
};

#[derive(Debug, Clone)]
pub enum NetworkMenuMessage {
    RoutedGateways(Result<RoutedGateways, <RoutedGatewaysSource as Source>::SourceError>),
    GatewayLatencies(Result<GatewayLatencies, <GatewayLatenciesSource as Source>::SourceError>),
    Wifi(Result<Wifi, <WifiSource as Source>::SourceError>),
    WifiAdapter(String, WifiAdapterMessage),
    MobileModems(Result<MobileModems, <MobileModemsSource as Source>::SourceError>),
    MobileModem(String, MobileModemMessage),
    Ethernet(Result<Ethernet, <EthernetSource as Source>::SourceError>),
    EthernetPort(String, EthernetPortMessage),
    Bluetooth(Box<Result<Bluetooth, <BluetoothSource as Source>::SourceError>>),
    KernelErrors(Result<DeviceKernelErrors, <DeviceKernelErrorsSource as Source>::SourceError>),
    BluetoothAdapter(String, BluetoothAdapterMessage),
    Reachability(ReachabilityMessage),
    Tailnet(TailnetMessage),
    VpnTunnels(VpnTunnelsMessage),
    Shared(NodeStateMessage),
}

impl NetworkMenu {
    fn renewed_groups(
        &mut self,
        fresh_keys: &[NetworkGroupKey],
        connected_controllers: &LatestSourceValue<ConnectedControllersSource>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<NetworkMenuMessage> {
        renew_groups(
            &mut self.groups,
            |_key| true,
            fresh_keys,
            &self.stored,
            NetworkInput {
                readings: &self.readings,
                connected_controllers,
            },
            config,
            clock,
        )
    }
}

impl MenuNode for NetworkMenu {
    type Zone = TopStartZone;

    fn discovered_groups() -> Vec<ListedGroup> {
        vec![
            ListedGroup::discovered::<WifiAdapterGroup>(
                IndicatorGroupFamily::WifiAdapters,
                WifiAdapterGroup::discovered_glyph(),
                &WifiAdapterGroup::listed_indicators(),
            )
            .with_discovered(WifiAdapterGroup::discovered_indicators()),
            ListedGroup::discovered::<MobileModemGroup>(
                IndicatorGroupFamily::MobileModems,
                MobileModemGroup::discovered_glyph(),
                &MobileModemGroup::listed_indicators(),
            )
            .with_discovered(MobileModemGroup::discovered_indicators()),
            ListedGroup::discovered::<EthernetPortGroup>(
                IndicatorGroupFamily::EthernetPorts,
                EthernetPortGroup::discovered_glyph(),
                &EthernetPortGroup::listed_indicators(),
            )
            .with_discovered(EthernetPortGroup::discovered_indicators()),
            ListedGroup::discovered::<BluetoothAdapterGroup>(
                IndicatorGroupFamily::BluetoothAdapters,
                BluetoothAdapterGroup::discovered_glyph(),
                &BluetoothAdapterGroup::listed_indicators(),
            )
            .with_discovered(BluetoothAdapterGroup::discovered_indicators()),
        ]
    }

    fn child_input<'node>(
        &'node self,
        connected_controllers: &'node LatestSourceValue<ConnectedControllersSource>,
        _config: &'node Config,
    ) -> Self::ChildInput<'node> {
        self.input(connected_controllers)
    }

    fn update(
        &mut self,
        message: NetworkMenuMessage,
        connected_controllers: &LatestSourceValue<ConnectedControllersSource>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<NetworkMenuMessage> {
        let group_key = match &message {
            NetworkMenuMessage::WifiAdapter(device, _message) => {
                NetworkGroupKey::WifiAdapter(device.clone())
            }
            NetworkMenuMessage::MobileModem(modem_path, _message) => {
                NetworkGroupKey::MobileModem(modem_path.clone())
            }
            NetworkMenuMessage::EthernetPort(port_name, _message) => {
                NetworkGroupKey::EthernetPort(port_name.clone())
            }
            NetworkMenuMessage::BluetoothAdapter(controller_name, _message) => {
                NetworkGroupKey::BluetoothAdapter(controller_name.clone())
            }
            NetworkMenuMessage::Reachability(_) => NetworkGroupKey::Reachability,
            NetworkMenuMessage::Tailnet(_) => NetworkGroupKey::Tailnet,
            NetworkMenuMessage::VpnTunnels(_) => NetworkGroupKey::VpnTunnels,
            NetworkMenuMessage::Wifi(delivery) => {
                self.readings.wifi.receive(delivery.clone(), clock);
                let fresh_keys = self.reconcile_wifi_adapters();
                return self.renewed_groups(&fresh_keys, connected_controllers, config, clock);
            }
            NetworkMenuMessage::MobileModems(delivery) => {
                self.readings.mobile_modems.receive(delivery.clone(), clock);
                let fresh_keys = self.reconcile_mobile_modems();
                return self.renewed_groups(&fresh_keys, connected_controllers, config, clock);
            }
            NetworkMenuMessage::Ethernet(delivery) => {
                self.readings.ethernet.receive(delivery.clone(), clock);
                let fresh_keys = self.reconcile_ethernet_ports();
                return self.renewed_groups(&fresh_keys, connected_controllers, config, clock);
            }
            NetworkMenuMessage::Bluetooth(delivery) => {
                let notices = self.receive_bluetooth(delivery.as_ref().clone(), config, clock);
                let fresh_keys = self.reconcile_bluetooth_adapters();
                let renewed =
                    self.renewed_groups(&fresh_keys, connected_controllers, config, clock);
                return notices
                    .into_iter()
                    .map(NodeAction::Notify)
                    .chain([renewed])
                    .collect();
            }
            NetworkMenuMessage::KernelErrors(outcome) => {
                self.readings.kernel_errors.receive(outcome.clone(), clock);
                return self.renewed_groups(&[], connected_controllers, config, clock);
            }
            NetworkMenuMessage::RoutedGateways(delivery) => {
                self.readings
                    .routed_gateways
                    .receive(delivery.clone(), clock);
                match self.readings.routed_gateways.get() {
                    Some(_) => self.readings.gateway_latencies.inputs_found(),
                    None => self.readings.gateway_latencies.inputs_missing(),
                }
                return NodeAction::None;
            }
            NetworkMenuMessage::GatewayLatencies(delivery) => {
                self.readings
                    .gateway_latencies
                    .receive(delivery.clone(), clock);
                return NodeAction::None;
            }
            NetworkMenuMessage::Shared(shared) => {
                self.system_bus.adopt(shared);
                self.stored.update(shared);
                let input = NetworkInput {
                    readings: &self.readings,
                    connected_controllers,
                };
                return share_state_change(&mut self.groups, shared, input, config, clock);
            }
        };
        let input = NetworkInput {
            readings: &self.readings,
            connected_controllers,
        };
        match self.groups.get_mut(&group_key) {
            Some(group) => group.update(group_key, message, input, config, clock),
            None => NodeAction::None,
        }
    }

    fn subscription<'node>(
        &'node self,
        connected_controllers: &'node LatestSourceValue<ConnectedControllersSource>,
        config: &'node Config,
    ) -> Subscription<NetworkMenuMessage> {
        let gateways = if self
            .groups
            .values()
            .any(|group| group.menu_reading_liveness() == Liveness::Open)
        {
            Subscription::batch([
                self.system_bus
                    .subscription(|system_bus| {
                        source_subscription(RoutedGatewaysSource { system_bus })
                    })
                    .map(NetworkMenuMessage::RoutedGateways),
                self.readings
                    .routed_gateways
                    .get()
                    .map_or_else(Subscription::none, |routed_gateways| {
                        source_subscription(GatewayLatenciesSource {
                            routed: routed_gateways.clone(),
                        })
                    })
                    .map(NetworkMenuMessage::GatewayLatencies),
            ])
        } else {
            Subscription::none()
        };
        Subscription::batch([
            gateways,
            self.system_bus
                .subscription(|system_bus| source_subscription(WifiSource { system_bus }))
                .map(NetworkMenuMessage::Wifi),
            self.system_bus
                .subscription(|system_bus| source_subscription(MobileModemsSource { system_bus }))
                .map(NetworkMenuMessage::MobileModems),
            self.system_bus
                .subscription(|system_bus| source_subscription(EthernetSource { system_bus }))
                .map(NetworkMenuMessage::Ethernet),
            self.system_bus
                .subscription(|system_bus| source_subscription(BluetoothSource { system_bus }))
                .map(|delivery| NetworkMenuMessage::Bluetooth(Box::new(delivery))),
            source_subscription(DeviceKernelErrorsSource).map(NetworkMenuMessage::KernelErrors),
            self.group_subscriptions(self.input(connected_controllers), config),
        ])
    }
}
