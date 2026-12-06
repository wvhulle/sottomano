use std::borrow::Cow;

use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
};

use super::{ColorTemperatureBusRequest, ColorTemperatureGroup, ColorTemperatureInteraction};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
        toggle_control::SwitchPresses,
        unit_switch::{ServiceReadiness, UnitSwitchFace},
    },
    panel_menus::{
        display_menu::color_temperature_group::ColorTemperatureGroupNode,
        menu_routing::PanelMenusMessage,
    },
};

pub const SUN_FOLLOW: UnitSwitchFace = UnitSwitchFace {
    name: Cow::Borrowed("Sun follow"),
    icon: Phosphor::SunHorizon(Weight::Regular),
    presses: SwitchPresses {
        turning_on: "warm the screen at sunset and cool it at sunrise again",
        turning_off: "stop shifting screen colour with the sun; keep the current temperature",
    },
};

impl ColorTemperatureGroup {
    pub(super) fn sun_follow_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.auto
            .switch_indicator(ServiceReadiness::Serving)
            .map(|switch_indicator| {
                switch_indicator
                    .wired_switch_indicator(ColorTemperatureInteraction::AutoPressed)
                    .with_hover_card(Box::new(move |_| {
                        self.auto.hover_card(ServiceReadiness::Serving)
                    }))
                    .refreshed_by(ColorTemperatureInteraction::OnBuses(
                        ColorTemperatureBusRequest::Refresh,
                    ))
            })
            .into_iter()
            .collect()
    }
}

pub struct SunFollowRow<'model> {
    pub group: ColorTemperatureGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for SunFollowRow<'model> {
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
