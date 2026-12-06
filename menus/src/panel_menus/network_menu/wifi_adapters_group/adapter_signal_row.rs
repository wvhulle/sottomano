use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::network_connectivity::{
    interface_bus_attachment::AdapterIdentity,
    network_manager_proxies::{LinkPhase, NetworkName, RadioPower},
    wifi_connection::{
        AccessPointAssociation, AdapterAddressing, WifiAdapter, WifiAdapterDetails, WifiDetails,
    },
};

use super::{WifiAdapterNode, WifiAdaptersGroup};
use crate::{
    group_indicators::{
        gauge::percent_fill,
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        menu_routing::PanelMenusMessage, network_menu::interface_address_sections::signal_level,
    },
};

pub struct AdapterSignalIndicator<'view> {
    pub adapter: &'view WifiAdapter,
    pub radio_power: RadioPower,
}

impl<'view> AdapterSignalIndicator<'view> {
    pub fn indicator(self) -> GroupIndicator<'view> {
        let (state, gauge) = match &self.adapter.link {
            AccessPointAssociation::Associated(link) => {
                let fill = percent_fill(link.signal);
                (
                    StatusLook {
                        severity: signal_level(link.signal),
                        ..StatusLook::default()
                    },
                    ReadoutGauge::Gauged { fill, live: fill },
                )
            }
            AccessPointAssociation::Unassociated => (
                StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                },
                ReadoutGauge::Ungauged,
            ),
        };
        let state = if self.adapter.link_state == LinkPhase::Switching {
            StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            }
        } else {
            state
        };
        GroupIndicator::glyph_only("Signal", Phosphor::WifiHigh(Weight::Regular).into())
            .with_status_look(state)
            .with_readout(IndicatorReadout {
                label: ReadoutLabel::Unlabeled,
                gauge,
                badge: ReadoutBadge::Unbadged,
            })
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }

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

impl WifiAdaptersGroup {
    pub(super) fn adapter_signal_row<'view>(
        &'view self,
        adapter: &'view WifiAdapter,
        radio_power: RadioPower,
    ) -> GroupIndicator<'view> {
        AdapterSignalIndicator {
            adapter,
            radio_power,
        }
        .indicator()
        .with_hover_card(Box::new(move |_| {
            self.adapter_signal_hover_card(adapter, radio_power)
        }))
        .with_section_source::<WifiDetails>(super::details_card_sources)
    }

    fn adapter_signal_hover_card(
        &self,
        adapter: &WifiAdapter,
        radio_power: RadioPower,
    ) -> Vec<Section> {
        let signal_indicator = AdapterSignalIndicator {
            adapter,
            radio_power,
        };
        let mut sections = self.wifi.hover_card_with(signal_indicator.hover_card());
        sections.extend(self.adapter_detail_sections(&adapter.device, adapter_identity_sections));
        sections
    }
}

pub struct AdapterSignalRow<'model> {
    pub group: WifiAdapterNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for AdapterSignalRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
