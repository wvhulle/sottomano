use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::network_connectivity::{
    interface_bus_attachment::AdapterIdentity,
    network_manager_proxies::{LinkPhase, NetworkName, RadioPower},
    wifi_connection::{AccessPointAssociation, AdapterAddressing, WifiAdapterDetails},
};
use sottomano_toml_config::Config;

use super::wifi_adapter::{WifiAdapterReadings, WifiRowInput};
use crate::{
    group_indicators::{
        gauge::{Gauge, percent_fill},
        node_tree::{
            IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode,
        },
    },
    top_start_zone::network_menu::interface_address_sections::signal_level,
};

pub(super) const SIGNAL_NAME: &str = "Signal";

fn signal_link_sections(readings: &WifiAdapterReadings) -> Vec<Section> {
    let adapter = &readings.adapter;
    let AccessPointAssociation::Associated(link) = &adapter.link else {
        let radio_state = match readings.radio_power {
            RadioPower::On => "disconnected",
            RadioPower::Off => "radio off",
        };
        return vec![Section::new(
            "Link",
            dictionary_table([
                LabeledValue::new("Interface Name", adapter.device.as_str()),
                LabeledValue::new("WiFi", radio_state),
            ]),
        )];
    };
    let network_name = match &link.ssid {
        NetworkName::Broadcast(ssid) => {
            vec![LabeledValue::new("Network Name (SSID)", ssid.as_str())]
        }
        NetworkName::Hidden => Vec::new(),
    };
    vec![Section::new(
        "Link",
        dictionary_table(network_name.into_iter().chain([
            LabeledValue::new(
                "Signal Strength",
                Quantity::share(percent_fill(link.signal)),
            ),
            LabeledValue::new("Security Type", link.security.as_str()),
            LabeledValue::new("Frequency Band", Quantity::clock_megahertz(link.frequency)),
            LabeledValue::new("Interface Name", adapter.device.as_str()),
        ])),
    )]
}

fn adapter_identity_sections(details: &WifiAdapterDetails) -> Vec<Section> {
    let mac_section = match &details.addressing {
        AdapterAddressing::Addressed(addressing) => vec![Section::new(
            "Addresses",
            dictionary_table([LabeledValue::new("MAC Address", addressing.mac.as_str())]),
        )],
        AdapterAddressing::Disconnected => Vec::new(),
    };
    let identity_section = match &details.adapter {
        AdapterIdentity::Identified(adapter) => vec![Section::from(adapter)],
        AdapterIdentity::Virtual => Vec::new(),
    };
    mac_section.into_iter().chain(identity_section).collect()
}

pub struct AdapterSignal {
    pub state: IndicatorState,
}

impl AdapterSignal {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(SIGNAL_NAME)
    }

    pub fn sections(&self, readings: &WifiAdapterReadings) -> Vec<Section> {
        signal_link_sections(readings)
            .into_iter()
            .chain(readings.adapter_detail_sections(adapter_identity_sections))
            .collect()
    }

    fn status_look(readings: &WifiAdapterReadings) -> StatusLook {
        match &readings.adapter.link {
            _ if readings.adapter.link_state == LinkPhase::Switching => StatusLook {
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
        }
    }

    pub(super) fn icon_view<'node>(
        &self,
        config: &Config,
        readings: &WifiAdapterReadings,
    ) -> Element<'node, NodeStateMessage> {
        status_glyph(
            Phosphor::WifiHigh(Weight::Regular).into(),
            Self::status_look(readings),
            config.theme.font.icon_size_px,
        )
    }

    pub(super) fn value_view<'node>(
        &self,
        config: &'node Config,
        readings: &'node WifiAdapterReadings,
    ) -> Element<'node, NodeStateMessage> {
        readings
            .freshness
            .value(&readings.adapter)
            .view(config, |adapter| match &adapter.link {
                AccessPointAssociation::Associated(link) => Gauge::new(
                    percent_fill(link.signal),
                    Self::status_look(readings),
                    config.theme.font.icon_size_px,
                    config.theme.line_widths.fill_gauges,
                )
                .into(),
                AccessPointAssociation::Unassociated => Space::new().into(),
            })
    }
}

impl PanelNode for AdapterSignal {
    type Message = NodeStateMessage;
    type Input<'input> = WifiRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: WifiRowInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, input.readings))
                    .value(self.value_view(config, input.readings))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config, input.readings))
                .value(self.value_view(config, input.readings))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.readings),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message).into()
    }
}
