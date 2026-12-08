use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBadge, SectionBody, SectionContent, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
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

use super::wifi_adapter::WifiAdapterReadings;
use crate::{
    group_indicators::{
        gauge::{Gauge, percent_fill},
        node_tree::{
            CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
            PanelItem, PanelNode,
        },
    },
    top_start_zone::network_menu::interface_address_sections::signal_level,
};

pub(super) const SIGNAL_NAME: &str = "Signal";

fn signal_link_section(readings: &WifiAdapterReadings) -> SectionBody {
    let adapter = &readings.adapter;
    let AccessPointAssociation::Associated(link) = &adapter.link else {
        let radio_state = match readings.radio_power {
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

fn adapter_hardware_sections(readings: &WifiAdapterReadings) -> Option<Section> {
    let details = readings
        .details
        .get()?
        .adapters
        .iter()
        .find(|adapter_details| adapter_details.device == readings.adapter.device)?;
    match &details.adapter {
        AdapterIdentity::Identified(adapter) => Some(Section {
            title: "Hardware",
            badge: SectionBadge::ShellBuilt,
            body: SectionBody::from(adapter),
        }),
        AdapterIdentity::Virtual => None,
    }
}

pub struct AdapterSignal {
    pub state: IndicatorState,
}

impl AdapterSignal {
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

    pub fn icon_view<'node>(
        config: &Config,
        readings: &WifiAdapterReadings,
    ) -> Element<'node, NodeStateMessage> {
        status_glyph(
            Phosphor::WifiHigh(Weight::Regular).into(),
            AdapterSignal::status_look(readings),
            config.theme.font.icon_size_px,
        )
    }

    pub fn value_view<'node>(
        config: &'node Config,
        readings: &'node WifiAdapterReadings,
    ) -> Element<'node, NodeStateMessage> {
        readings
            .freshness
            .value(&readings.adapter)
            .view(config, |adapter| match &adapter.link {
                AccessPointAssociation::Associated(link) => Gauge::new(
                    percent_fill(link.signal),
                    AdapterSignal::status_look(readings),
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
    type FromParent<'parent> = &'parent WifiAdapterReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| Self::icon_view(config, from_parent))
                    .value(Self::value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(Self::icon_view(config, from_parent))
                .value(Self::value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Self::value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for AdapterSignal {
    fn name(&self) -> NodeName {
        NodeName::fixed(SIGNAL_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let readings = from_parent;
        let sections: Vec<Section> = {
            [
                Section {
                    title: "Link",
                    badge: SectionBadge::ShellBuilt,
                    body: signal_link_section(readings),
                },
                readings.adapter_detail_section(adapter_identity_section),
            ]
            .into_iter()
            .chain(adapter_hardware_sections(readings))
            .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
