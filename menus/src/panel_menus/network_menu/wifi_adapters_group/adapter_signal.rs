use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    SnapshotSource,
    network_connectivity::{
        interface_bus_attachment::AdapterIdentity,
        network_manager_proxies::{LinkPhase, NetworkName, RadioPower},
        wifi_connection::{
            AccessPointAssociation, AdapterAddressing, WifiAdapter, WifiAdapterDetails, WifiDetails,
        },
    },
};
use sottomano_toml_config::Config;

use super::{
    WifiAdaptersGroup, WifiAdaptersInteraction, WifiAdaptersMessage, details_card_sources,
};
use crate::{
    group_indicators::{
        gauge::percent_fill,
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutGauge},
        panel_node::{ErasedNode, Held, Indicator, PanelNode, SharedSource},
    },
    panel_menus::network_menu::{
        interface_address_sections::signal_level, wifi_adapters_group::Wifi,
    },
};

pub struct AdapterSignalIndicator<'view> {
    pub adapter: &'view WifiAdapter,
    pub radio_power: RadioPower,
}

impl AdapterSignalIndicator<'_> {
    pub fn hover_card(&self) -> Vec<Section> {
        let AccessPointAssociation::Associated(link) = &self.adapter.link else {
            let radio_state = match self.radio_power {
                RadioPower::On => "disconnected",
                RadioPower::Off => "radio off",
            };
            return vec![Section::new(
                "Link",
                dictionary_table([
                    LabeledValue::new("Interface Name", self.adapter.device.as_str()),
                    LabeledValue::new("WiFi", radio_state),
                ]),
            )];
        };
        let mut link_entries = Vec::new();
        if let NetworkName::Broadcast(ssid) = &link.ssid {
            link_entries.push(LabeledValue::new("Network Name (SSID)", ssid.as_str()));
        }
        link_entries.extend([
            LabeledValue::new(
                "Signal Strength",
                Quantity::share(percent_fill(link.signal)),
            ),
            LabeledValue::new("Security Type", link.security.as_str()),
            LabeledValue::new("Frequency Band", Quantity::clock_megahertz(link.frequency)),
            LabeledValue::new("Interface Name", self.adapter.device.as_str()),
        ]);
        vec![Section::new("Link", dictionary_table(link_entries))]
    }
}

pub fn adapter_identity_sections(details: &WifiAdapterDetails) -> Vec<Section> {
    let mut sections = Vec::new();
    if let AdapterAddressing::Addressed(addressing) = &details.addressing {
        sections.push(Section::new(
            "Addresses",
            dictionary_table([LabeledValue::new("MAC Address", addressing.mac.as_str())]),
        ));
    }
    if let AdapterIdentity::Identified(adapter) = &details.adapter {
        sections.push(Section::from(adapter));
    }
    sections
}

pub struct AdapterSignal<'model> {
    pub wifi_adapters: &'model WifiAdaptersGroup,
    pub wifi: &'model Wifi,
    pub adapter: &'model WifiAdapter,
}

impl<'model> PanelNode<'model> for AdapterSignal<'model> {
    type Message = WifiAdaptersMessage;
    type Interaction = WifiAdaptersInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed("Signal")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::WifiHigh(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let signal = AdapterSignalIndicator {
            adapter: self.adapter,
            radio_power: self.wifi.radio_power,
        };
        self.wifi_adapters
            .wifi
            .hover_card_with(signal.hover_card())
            .into_iter()
            .chain(
                self.wifi_adapters
                    .adapter_detail_sections(&self.adapter.device, adapter_identity_sections),
            )
            .map(ErasedNode::from)
            .chain([SharedSource::listed(
                WifiDetails::NAME,
                details_card_sources,
            )])
            .collect()
    }
}

impl<'model> Indicator<'model> for AdapterSignal<'model> {
    type Reading = Wifi;

    fn reading(&self) -> Held<'model, Wifi> {
        Held::from(&self.wifi_adapters.wifi)
    }

    fn readout(
        &self,
        _wifi: &'model Wifi,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        match &self.adapter.link {
            AccessPointAssociation::Associated(link) => {
                let fill = percent_fill(link.signal);
                IndicatorReadout {
                    gauge: ReadoutGauge::Gauged { fill, live: fill },
                    ..IndicatorReadout::default()
                }
            }
            AccessPointAssociation::Unassociated => IndicatorReadout::default(),
        }
    }

    fn alert(&self, _wifi: &'model Wifi, _config: &'model Config, _clock: Clock) -> IndicatorAlert {
        let state = match &self.adapter.link {
            _ if self.adapter.link_state == LinkPhase::Switching => StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            },
            AccessPointAssociation::Associated(link) => StatusLook {
                severity: signal_level(link.signal),
                ..StatusLook::default()
            },
            AccessPointAssociation::Unassociated => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        };
        IndicatorAlert::new("Signal", state)
    }
}
