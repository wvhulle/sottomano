use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::DesktopBuses;
use sottomano_toml_config::Config;

use super::{
    NetworkMenu,
    bluetooth_adapters_group::{BluetoothAdaptersGroup, BluetoothInteraction, BluetoothMessage},
    ethernet_ports_group::{
        EthernetPortsBusRequest, EthernetPortsInteraction, EthernetPortsMessage,
    },
    mobile_modems_group::{MobileModemsGroup, MobileModemsInteraction, MobileModemsMessage},
    reachability_group::{
        ReachabilityBusRequest, ReachabilityGroup, ReachabilityInteraction, ReachabilityMessage,
    },
    tailnet_group::{TailnetBusRequest, TailnetInteraction, TailnetMessage},
    vpn_tunnels_group::{VpnTunnelsBusRequest, VpnTunnelsInteraction, VpnTunnelsMessage},
    wifi_adapters_group::{WifiAdaptersBusRequest, WifiAdaptersInteraction, WifiAdaptersMessage},
};
use crate::{
    group_indicators::indicator_group_interaction::IndicatorGroupInteraction,
    group_menus::group_source_demand::GroupSourceDemand,
    panel_menus::{
        menu_routing::{PanelMenusInteraction, PanelMenusMessage},
        menu_update::MenuUpdate,
    },
};

#[derive(Debug)]
pub enum NetworkMenuMessage {
    WifiAdapters(WifiAdaptersMessage),
    MobileModems(MobileModemsMessage),
    EthernetPorts(EthernetPortsMessage),
    BluetoothAdapters(BluetoothMessage),
    Reachability(ReachabilityMessage),
    Tailnet(TailnetMessage),
    VpnTunnels(VpnTunnelsMessage),
}

#[derive(Debug, Clone)]
pub enum NetworkMenuInteraction {
    WifiAdapters(WifiAdaptersInteraction),
    MobileModems(MobileModemsInteraction),
    EthernetPorts(EthernetPortsInteraction),
    BluetoothAdapters(BluetoothInteraction),
    Reachability(ReachabilityInteraction),
    Tailnet(TailnetInteraction),
    VpnTunnels(VpnTunnelsInteraction),
}

impl NetworkMenu {
    pub fn update(
        &mut self,
        message: NetworkMenuMessage,
        clock: Clock,
        config: &Config,
    ) -> MenuUpdate<NetworkMenuMessage> {
        match message {
            NetworkMenuMessage::WifiAdapters(delivery) => {
                MenuUpdate::from(self.wifi_adapters_group.update(delivery, clock))
                    .map(NetworkMenuMessage::WifiAdapters)
            }
            NetworkMenuMessage::MobileModems(delivery) => {
                MenuUpdate::from(self.mobile_modems_group.update(delivery, clock))
                    .map(NetworkMenuMessage::MobileModems)
            }
            NetworkMenuMessage::EthernetPorts(delivery) => {
                MenuUpdate::from(self.ethernet_ports_group.update(delivery, clock))
                    .map(NetworkMenuMessage::EthernetPorts)
            }
            NetworkMenuMessage::BluetoothAdapters(delivery) => {
                MenuUpdate::from(self.bluetooth_adapters_group.update(
                    delivery,
                    clock,
                    &config.panel_menus.network.bluetooth.sounds,
                ))
                .map(NetworkMenuMessage::BluetoothAdapters)
            }
            NetworkMenuMessage::Reachability(delivery) => {
                MenuUpdate::from(self.reachability_group.update(
                    delivery,
                    &config.panel_menus.network.reachability,
                    clock,
                ))
                .map(NetworkMenuMessage::Reachability)
            }
            NetworkMenuMessage::Tailnet(delivery) => {
                MenuUpdate::from(self.tailnet_group.update(delivery, clock))
                    .map(NetworkMenuMessage::Tailnet)
            }
            NetworkMenuMessage::VpnTunnels(delivery) => {
                MenuUpdate::from(self.vpn_tunnels_group.update(delivery, clock))
                    .map(NetworkMenuMessage::VpnTunnels)
            }
        }
    }

    pub fn interact(
        &mut self,
        interaction: NetworkMenuInteraction,
        config: &Config,
        clock: Clock,
    ) -> MenuUpdate<NetworkMenuMessage> {
        match interaction {
            NetworkMenuInteraction::WifiAdapters(interaction) => {
                MenuUpdate::from(self.wifi_adapters_group.interact(interaction))
                    .map(NetworkMenuMessage::WifiAdapters)
            }
            NetworkMenuInteraction::MobileModems(interaction) => {
                MenuUpdate::from(self.mobile_modems_group.interact(interaction))
                    .map(NetworkMenuMessage::MobileModems)
            }
            NetworkMenuInteraction::EthernetPorts(interaction) => {
                MenuUpdate::from(self.ethernet_ports_group.interact(interaction))
                    .map(NetworkMenuMessage::EthernetPorts)
            }
            NetworkMenuInteraction::BluetoothAdapters(interaction) => {
                MenuUpdate::from(self.bluetooth_adapters_group.interact(interaction))
                    .map(NetworkMenuMessage::BluetoothAdapters)
            }
            NetworkMenuInteraction::Reachability(interaction) => {
                MenuUpdate::from(self.reachability_group.interact(interaction))
                    .map(NetworkMenuMessage::Reachability)
            }
            NetworkMenuInteraction::Tailnet(interaction) => {
                MenuUpdate::from(self.tailnet_group.interact(interaction, config, clock))
                    .map(NetworkMenuMessage::Tailnet)
            }
            NetworkMenuInteraction::VpnTunnels(interaction) => {
                MenuUpdate::from(self.vpn_tunnels_group.interact(interaction))
                    .map(NetworkMenuMessage::VpnTunnels)
            }
        }
    }

    pub fn bus_subscription(
        &self,
        buses: &DesktopBuses,
        config: &Config,
        source_demand: impl Fn(IndicatorGroupFamily) -> GroupSourceDemand,
    ) -> Subscription<NetworkMenuMessage> {
        Subscription::batch([
            self.reachability_group
                .subscription(
                    &config.panel_menus.network.reachability,
                    buses,
                    source_demand(IndicatorGroupFamily::Reachability),
                )
                .map(NetworkMenuMessage::Reachability),
            self.tailnet_group
                .subscription(&source_demand(IndicatorGroupFamily::Tailnet))
                .map(NetworkMenuMessage::Tailnet),
            self.vpn_tunnels_group
                .subscription(buses, &source_demand(IndicatorGroupFamily::VpnTunnels))
                .map(NetworkMenuMessage::VpnTunnels),
            self.wifi_adapters_group
                .subscription(buses, source_demand(IndicatorGroupFamily::WifiAdapters))
                .map(NetworkMenuMessage::WifiAdapters),
            MobileModemsGroup::subscription(buses).map(NetworkMenuMessage::MobileModems),
            self.ethernet_ports_group
                .subscription(buses, source_demand(IndicatorGroupFamily::EthernetPorts))
                .map(NetworkMenuMessage::EthernetPorts),
            BluetoothAdaptersGroup::subscription(buses).map(NetworkMenuMessage::BluetoothAdapters),
        ])
    }
}

#[derive(Debug, Clone)]
pub enum NetworkMenuBusRequest {
    WifiAdapters(WifiAdaptersBusRequest),
    EthernetPorts(EthernetPortsBusRequest),
    Reachability(ReachabilityBusRequest),
    Tailnet(TailnetBusRequest),
    VpnTunnels(VpnTunnelsBusRequest),
}

impl TryFrom<NetworkMenuInteraction> for NetworkMenuBusRequest {
    type Error = NetworkMenuInteraction;

    fn try_from(interaction: NetworkMenuInteraction) -> Result<Self, Self::Error> {
        match interaction {
            NetworkMenuInteraction::WifiAdapters(WifiAdaptersInteraction::OnBuses(request)) => {
                Ok(Self::WifiAdapters(request))
            }
            NetworkMenuInteraction::EthernetPorts(EthernetPortsInteraction::OnBuses(request)) => {
                Ok(Self::EthernetPorts(request))
            }
            NetworkMenuInteraction::Reachability(ReachabilityInteraction::OnBuses(request)) => {
                Ok(Self::Reachability(request))
            }
            NetworkMenuInteraction::Tailnet(TailnetInteraction::OnBuses(request)) => {
                Ok(Self::Tailnet(request))
            }
            NetworkMenuInteraction::VpnTunnels(VpnTunnelsInteraction::OnBuses(request)) => {
                Ok(Self::VpnTunnels(request))
            }
            local => Err(local),
        }
    }
}

impl NetworkMenu {
    pub fn on_buses(
        &mut self,
        request: NetworkMenuBusRequest,
        buses: &DesktopBuses,
        config: &Config,
        clock: Clock,
    ) -> MenuUpdate<NetworkMenuMessage> {
        match request {
            NetworkMenuBusRequest::WifiAdapters(request) => MenuUpdate::from(
                self.wifi_adapters_group
                    .on_buses(request, config, buses, clock),
            )
            .map(NetworkMenuMessage::WifiAdapters),
            NetworkMenuBusRequest::EthernetPorts(request) => MenuUpdate::from(
                self.ethernet_ports_group
                    .on_buses(request, config, buses, clock),
            )
            .map(NetworkMenuMessage::EthernetPorts),
            NetworkMenuBusRequest::Reachability(request) => {
                MenuUpdate::from(ReachabilityGroup::on_buses(request, buses))
                    .map(NetworkMenuMessage::Reachability)
            }
            NetworkMenuBusRequest::Tailnet(request) => {
                MenuUpdate::from(self.tailnet_group.on_buses(request, config, buses, clock))
                    .map(NetworkMenuMessage::Tailnet)
            }
            NetworkMenuBusRequest::VpnTunnels(request) => MenuUpdate::from(
                self.vpn_tunnels_group
                    .on_buses(request, config, buses, clock),
            )
            .map(NetworkMenuMessage::VpnTunnels),
        }
    }
}

impl From<NetworkMenuInteraction> for IndicatorGroupInteraction {
    fn from(interaction: NetworkMenuInteraction) -> Self {
        IndicatorGroupInteraction::from(PanelMenusInteraction::Network(interaction))
    }
}

impl From<WifiAdaptersInteraction> for IndicatorGroupInteraction {
    fn from(interaction: WifiAdaptersInteraction) -> Self {
        IndicatorGroupInteraction::from(NetworkMenuInteraction::WifiAdapters(interaction))
    }
}

impl From<MobileModemsInteraction> for IndicatorGroupInteraction {
    fn from(interaction: MobileModemsInteraction) -> Self {
        IndicatorGroupInteraction::from(NetworkMenuInteraction::MobileModems(interaction))
    }
}

impl From<EthernetPortsInteraction> for IndicatorGroupInteraction {
    fn from(interaction: EthernetPortsInteraction) -> Self {
        IndicatorGroupInteraction::from(NetworkMenuInteraction::EthernetPorts(interaction))
    }
}

impl From<BluetoothInteraction> for IndicatorGroupInteraction {
    fn from(interaction: BluetoothInteraction) -> Self {
        IndicatorGroupInteraction::from(NetworkMenuInteraction::BluetoothAdapters(interaction))
    }
}

impl From<ReachabilityInteraction> for IndicatorGroupInteraction {
    fn from(interaction: ReachabilityInteraction) -> Self {
        IndicatorGroupInteraction::from(NetworkMenuInteraction::Reachability(interaction))
    }
}

impl From<TailnetInteraction> for IndicatorGroupInteraction {
    fn from(interaction: TailnetInteraction) -> Self {
        IndicatorGroupInteraction::from(NetworkMenuInteraction::Tailnet(interaction))
    }
}

impl From<VpnTunnelsInteraction> for IndicatorGroupInteraction {
    fn from(interaction: VpnTunnelsInteraction) -> Self {
        IndicatorGroupInteraction::from(NetworkMenuInteraction::VpnTunnels(interaction))
    }
}

impl From<WifiAdaptersMessage> for PanelMenusMessage {
    fn from(message: WifiAdaptersMessage) -> Self {
        PanelMenusMessage::Network(NetworkMenuMessage::WifiAdapters(message))
    }
}

impl From<MobileModemsMessage> for PanelMenusMessage {
    fn from(message: MobileModemsMessage) -> Self {
        PanelMenusMessage::Network(NetworkMenuMessage::MobileModems(message))
    }
}

impl From<EthernetPortsMessage> for PanelMenusMessage {
    fn from(message: EthernetPortsMessage) -> Self {
        PanelMenusMessage::Network(NetworkMenuMessage::EthernetPorts(message))
    }
}

impl From<BluetoothMessage> for PanelMenusMessage {
    fn from(message: BluetoothMessage) -> Self {
        PanelMenusMessage::Network(NetworkMenuMessage::BluetoothAdapters(message))
    }
}

impl From<ReachabilityMessage> for PanelMenusMessage {
    fn from(message: ReachabilityMessage) -> Self {
        PanelMenusMessage::Network(NetworkMenuMessage::Reachability(message))
    }
}

impl From<TailnetMessage> for PanelMenusMessage {
    fn from(message: TailnetMessage) -> Self {
        PanelMenusMessage::Network(NetworkMenuMessage::Tailnet(message))
    }
}

impl From<VpnTunnelsMessage> for PanelMenusMessage {
    fn from(message: VpnTunnelsMessage) -> Self {
        PanelMenusMessage::Network(NetworkMenuMessage::VpnTunnels(message))
    }
}
