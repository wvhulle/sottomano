use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::{Gauge, percent_fill},
    node_tree::{ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        interface_bus_attachment::AdapterIdentity,
        network_manager_proxies::{LinkPhase, NetworkName, RadioPower},
        wifi_connection::{
            AccessPointAssociation, AdapterAddressing, WifiAdapterDetails, WifiDetailsSource,
        },
    },
};
use sottomano_toml_config::Config;

use super::wifi_adapter::{WifiAdapterGroup, WifiAdapterInput, WifiIndicatorMessage};
use crate::network_menu::{
    discovery_freshness::DiscoveryFreshness, interface_address_sections::signal_level,
};

fn signal_link_section(row_input: WifiAdapterInput<'_>) -> SectionBody {
    let adapter = &row_input.adapter;
    let AccessPointAssociation::Associated(link) = &adapter.link else {
        let radio_state = match row_input.radio_power {
            RadioPower::On => "disconnected",
            RadioPower::Off => "radio off",
        };
        return SectionBody::from(dictionary_table([
            LabeledValue::new("Interface Name", adapter.device.as_str()),
            LabeledValue::new("WiFi", radio_state),
        ]));
    };
    let network_name = match &link.ssid {
        NetworkName::Broadcast(ssid) => {
            vec![LabeledValue::new("Network Name (SSID)", ssid.as_str())]
        }
        NetworkName::Hidden => Vec::new(),
    };
    SectionBody::from(dictionary_table(network_name.into_iter().chain([
        LabeledValue::new(
            "Signal Strength",
            Quantity::share(percent_fill(link.signal)),
        ),
        LabeledValue::new("Security Type", link.security.as_str()),
        LabeledValue::new("Frequency Band", Quantity::clock_megahertz(link.frequency)),
        LabeledValue::new("Interface Name", adapter.device.as_str()),
    ])))
}

fn adapter_identity_section(details: &WifiAdapterDetails) -> SectionBody {
    match &details.addressing {
        AdapterAddressing::Addressed(addressing) => {
            SectionBody::from(dictionary_table([LabeledValue::new(
                "MAC Address",
                addressing.mac.as_str(),
            )]))
        }
        AdapterAddressing::Disconnected => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("the adapter is disconnected".into()),
        },
    }
}

fn adapter_identity(input: WifiAdapterInput<'_>) -> Option<&AdapterIdentity> {
    input
        .details
        .get()?
        .adapters
        .iter()
        .find(|details| details.device == input.adapter.device)
        .map(|details| &details.adapter)
}

fn adapter_hardware_section(input: WifiAdapterInput<'_>) -> SectionBody {
    match adapter_identity(input) {
        Some(AdapterIdentity::Identified(adapter)) => SectionBody::from(adapter),
        Some(AdapterIdentity::Virtual) | None => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("a virtual adapter".into()),
        },
    }
}

fn signal_status_look(input: WifiAdapterInput<'_>) -> StatusLook {
    match &input.adapter.link {
        _ if input.adapter.link_state == LinkPhase::Switching => StatusLook {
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

pub struct AdapterSignal {
    pub state: ChildState,
    pub sections: BTreeMap<AdapterSignalSection, SectionNode<AdapterSignal>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AdapterSignalSection {
    Link,
    Identity,
    Hardware,
}

impl Default for AdapterSignal {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    AdapterSignalSection::Link,
                    SectionNode::<AdapterSignal>::listed(
                        "Link",
                        |_node, input, _config, _clock| {
                            input.discovery.section(|_| signal_link_section(input))
                        },
                    ),
                ),
                (
                    AdapterSignalSection::Identity,
                    SectionNode::<AdapterSignal>::listed(
                        WifiDetailsSource::NAME,
                        |_node, input, _config, _clock| {
                            input.adapter_detail_section(adapter_identity_section)
                        },
                    ),
                ),
                (
                    AdapterSignalSection::Hardware,
                    SectionNode::<AdapterSignal> {
                        title: "Hardware",
                        presence: |_node, input| match adapter_identity(input) {
                            Some(AdapterIdentity::Identified(_)) => Presence::Listed,
                            Some(AdapterIdentity::Virtual) | None => Presence::Unlisted,
                        },
                        draw: |_node, input, _config, _clock| {
                            input.details.section(|_| adapter_hardware_section(input))
                        },
                    },
                ),
            ]),
        }
    }
}

impl Display for AdapterSignal {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Signal")
    }
}

impl Index<AdapterSignalSection> for AdapterSignal {
    type Output = SectionNode<AdapterSignal>;

    fn index(&self, section: AdapterSignalSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for AdapterSignal {
    type ChildKey = AdapterSignalSection;
    type Child = SectionNode<AdapterSignal>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = WifiAdapterInput<'parent>;
    type Message = WifiIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = AdapterSignalSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<WifiAdapterGroup> for AdapterSignal {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::WifiHigh(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: WifiAdapterInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, WifiIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            signal_status_look(input),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: WifiAdapterInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, WifiIndicatorMessage> {
        ControlledValue::Uncontrolled(
            DiscoveryFreshness::from(input.discovery)
                .value(input.adapter)
                .view(config, |adapter| match &adapter.link {
                    AccessPointAssociation::Associated(link) => Gauge::new(
                        percent_fill(link.signal),
                        signal_status_look(input),
                        config.theme.font.icon_size_px,
                        config.theme.line_widths.fill_gauges,
                    )
                    .into(),
                    AccessPointAssociation::Unassociated => Space::new().into(),
                }),
        )
    }
}
