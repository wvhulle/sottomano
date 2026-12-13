use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::{Gauge, percent_fill},
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            shown_hover_card::HoverCard,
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

use super::wifi_adapter::WifiAdapterRowFromParent;
use crate::network_menu::{
    discovery_freshness::DiscoveryFreshness, interface_address_sections::signal_level,
};

pub(super) const SIGNAL_NAME: &str = "Signal";

fn signal_link_section(row_input: WifiAdapterRowFromParent<'_>) -> SectionBody {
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

fn adapter_hardware_sections(row_input: WifiAdapterRowFromParent<'_>) -> Option<Section> {
    let details = row_input
        .details
        .get()?
        .adapters
        .iter()
        .find(|adapter_details| adapter_details.device == row_input.adapter.device)?;
    match &details.adapter {
        AdapterIdentity::Identified(adapter) => Some(
            row_input
                .details
                .titled_section("Hardware", |_| SectionBody::from(adapter)),
        ),
        AdapterIdentity::Virtual => None,
    }
}

pub struct AdapterSignal {
    pub state: IndicatorState,
}

impl AdapterSignal {
    fn status_look(row_input: WifiAdapterRowFromParent<'_>) -> StatusLook {
        match &row_input.adapter.link {
            _ if row_input.adapter.link_state == LinkPhase::Switching => StatusLook {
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
        row_input: WifiAdapterRowFromParent<'_>,
    ) -> Element<'node, NodeStateMessage> {
        status_glyph(
            Phosphor::WifiHigh(Weight::Regular).into(),
            AdapterSignal::status_look(row_input),
            config.theme.font.icon_size_px,
        )
    }

    pub fn value_view<'node>(
        config: &'node Config,
        row_input: WifiAdapterRowFromParent<'node>,
    ) -> Element<'node, NodeStateMessage> {
        DiscoveryFreshness::from(row_input.discovery)
            .value(row_input.adapter)
            .view(config, |adapter| match &adapter.link {
                AccessPointAssociation::Associated(link) => Gauge::new(
                    percent_fill(link.signal),
                    AdapterSignal::status_look(row_input),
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
    type FromParent<'parent> = WifiAdapterRowFromParent<'parent>;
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
        let row_input = from_parent;
        let sections: Vec<Section> = {
            [
                row_input
                    .discovery
                    .titled_section("Link", |_| signal_link_section(row_input)),
                row_input.adapter_detail_section(adapter_identity_section),
            ]
            .into_iter()
            .chain(adapter_hardware_sections(row_input))
            .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
