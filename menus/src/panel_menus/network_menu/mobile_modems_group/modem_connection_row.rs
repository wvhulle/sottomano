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
    modem_manager_mobile::{Mobile, ModemFailure, ModemState},
    network_manager_proxies::{LinkPhase, RadioPower},
};

use super::{MobileModemNode, MobileModemsGroup, MobileModemsInteraction};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};
pub struct ModemConnectionSwitch<'view> {
    pub modem: &'view Mobile,
}

impl<'view> ModemConnectionSwitch<'view> {
    #[must_use]
    pub fn press_does(&self) -> &'static str {
        if self.modem.link_state() == LinkPhase::Up {
            "disconnect this modem"
        } else {
            "connect this modem"
        }
    }

    pub fn indicator(self) -> GroupIndicator<'view> {
        let glyph = if self.modem.link_state() == LinkPhase::Up {
            Phosphor::ToggleRight(Weight::Regular).into()
        } else {
            Phosphor::ToggleLeft(Weight::Regular).into()
        };
        GroupIndicator::glyph_only("Connection", glyph)
            .with_status_look(StatusLook::from(self.modem.link_state()))
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub fn hover_card(&self) -> Vec<Section> {
        let mut status_entries = Vec::new();
        if self.modem.state != ModemState::Unreported {
            status_entries.push(LabeledValue::new(
                "Connection State",
                self.modem.state.label(),
            ));
        }
        if let ModemState::Failed { reason } = self.modem.state
            && reason != ModemFailure::Unspecified
        {
            status_entries.push(LabeledValue::new("Failure Reason", reason.label()));
        }
        vec![Section::new("Status", dictionary_table(status_entries))]
    }
}

impl MobileModemsGroup {
    pub(super) fn modem_connection_rows<'view>(
        &'view self,
        modem: &'view Mobile,
    ) -> Vec<GroupIndicator<'view>> {
        if modem.radio_power() != RadioPower::On {
            return Vec::new();
        }
        let connection_switch = ModemConnectionSwitch { modem };
        let connection_press_does = connection_switch.press_does();
        vec![
            connection_switch
                .indicator()
                .with_hover_card(Box::new(move |_| self.modem_connection_hover_card(modem)))
                .on_switch_press(
                    modem.link_state(),
                    connection_press_does,
                    MobileModemsInteraction::ToggleModem(modem.modem_path.clone()),
                ),
        ]
    }

    fn modem_connection_hover_card(&self, modem: &Mobile) -> Vec<Section> {
        self.mobile_modems
            .hover_card_with(ModemConnectionSwitch { modem }.hover_card())
    }
}

pub struct ModemConnectionRow<'model> {
    pub group: MobileModemNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for ModemConnectionRow<'model> {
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
