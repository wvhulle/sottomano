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
use sottomano_system_readings::network_connectivity::network_manager_proxies::RadioPower;

use super::{MobileModemNode, MobileModemsGroup, MobileModemsInteraction};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
        toggle_control::SwitchPosition,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};
pub struct AllMobileRadiosSwitch {
    pub radio_power: RadioPower,
}

impl AllMobileRadiosSwitch {
    #[must_use]
    pub fn press_does(&self) -> &'static str {
        match self.radio_power {
            RadioPower::On => "turn all mobile radios off",
            RadioPower::Off => "turn all mobile radios on",
        }
    }

    pub fn indicator<'indicator>(self) -> GroupIndicator<'indicator> {
        let glyph = match self.radio_power {
            RadioPower::On => Phosphor::CellSignalFull(Weight::Regular).into(),
            RadioPower::Off => Phosphor::CellSignalSlash(Weight::Regular).into(),
        };
        GroupIndicator::glyph_only("All mobile radios", glyph)
            .with_status_look(StatusLook::from(SwitchPosition::from(self.radio_power)))
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Status",
            dictionary_table([LabeledValue::new(
                "All mobile radios",
                self.radio_power.label(),
            )]),
        )]
    }
}

impl MobileModemsGroup {
    pub(super) fn all_radios_row(&self) -> GroupIndicator<'_> {
        let any_radio_power = self.any_radio_power();
        let radios_switch = AllMobileRadiosSwitch {
            radio_power: any_radio_power,
        };
        let radios_press_does = radios_switch.press_does();
        radios_switch
            .indicator()
            .on_switch_press(
                any_radio_power,
                radios_press_does,
                MobileModemsInteraction::ToggleAllRadios,
            )
            .with_hover_card(Box::new(move |_| {
                self.all_radios_hover_card(any_radio_power)
            }))
    }

    fn any_radio_power(&self) -> RadioPower {
        let any_radio_on = self.mobile_modems.get().is_some_and(|mobile_modems| {
            mobile_modems
                .modems
                .iter()
                .any(|modem| modem.radio_power() == RadioPower::On)
        });
        if any_radio_on {
            RadioPower::On
        } else {
            RadioPower::Off
        }
    }

    fn all_radios_hover_card(&self, radio_power: RadioPower) -> Vec<Section> {
        self.mobile_modems
            .hover_card_with(AllMobileRadiosSwitch { radio_power }.hover_card())
    }
}

pub struct AllRadiosRow<'model> {
    pub group: MobileModemNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for AllRadiosRow<'model> {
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
