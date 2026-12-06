use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::network_connectivity::{
    network_manager_proxies::{LinkPhase, RadioPower},
    wifi_connection::{AdapterAddressing, WifiAdapter, WifiAdapterDetails},
};

use super::{WifiAdapterNode, WifiAdaptersGroup, WifiAdaptersInteraction};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        menu_routing::PanelMenusMessage,
        network_menu::interface_address_sections::link_stats_section,
    },
};

pub struct AdapterConnectionSwitch<'view> {
    pub adapter: &'view WifiAdapter,
}

impl<'view> AdapterConnectionSwitch<'view> {
    #[must_use]
    pub fn press_does(&self) -> &'static str {
        if self.adapter.link_state == LinkPhase::Up {
            "disconnect this Wi-Fi adapter"
        } else {
            "connect this Wi-Fi adapter"
        }
    }

    pub fn indicator(self) -> GroupIndicator<'view> {
        let glyph = if self.adapter.link_state == LinkPhase::Up {
            Phosphor::ToggleRight(Weight::Regular).into()
        } else {
            Phosphor::ToggleLeft(Weight::Regular).into()
        };
        GroupIndicator::glyph_only("Connection", glyph)
            .with_status_look(StatusLook::from(self.adapter.link_state))
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Adapter",
            dictionary_table([
                LabeledValue::new("Interface Name", self.adapter.device.as_str()),
                LabeledValue::new("Connection", self.adapter.link_state.label()),
            ]),
        )]
    }
}

pub fn adapter_radio_stats_sections(details: &WifiAdapterDetails) -> Vec<Section> {
    let AdapterAddressing::Addressed(addressing) = &details.addressing else {
        return Vec::new();
    };
    vec![link_stats_section(
        "Radio",
        "Radio Speed",
        addressing.bitrate,
        addressing.mtu,
        addressing.fault_counters,
    )]
}

impl WifiAdaptersGroup {
    pub(super) fn adapter_connection_rows<'view>(
        &'view self,
        adapter: &'view WifiAdapter,
        radio_power: RadioPower,
    ) -> Vec<GroupIndicator<'view>> {
        if radio_power != RadioPower::On {
            return Vec::new();
        }
        let connection_switch = AdapterConnectionSwitch { adapter };
        let connection_press_does = connection_switch.press_does();
        vec![
            connection_switch
                .indicator()
                .on_switch_press(
                    adapter.link_state,
                    connection_press_does,
                    WifiAdaptersInteraction::ToggleAdapter(adapter.device.clone()),
                )
                .with_hover_card(Box::new(move |_| {
                    self.adapter_connection_hover_card(adapter)
                })),
        ]
    }

    fn adapter_connection_hover_card(&self, adapter: &WifiAdapter) -> Vec<Section> {
        let mut sections = self
            .wifi
            .hover_card_with(AdapterConnectionSwitch { adapter }.hover_card());
        sections
            .extend(self.adapter_detail_sections(&adapter.device, adapter_radio_stats_sections));
        sections
    }
}

pub struct AdapterConnectionRow<'model> {
    pub group: WifiAdapterNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for AdapterConnectionRow<'model> {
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
