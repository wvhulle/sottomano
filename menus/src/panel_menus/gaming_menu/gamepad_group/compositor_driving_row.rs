use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::{Section, SectionWidget, hover_card_source_delivery::HoverCard},
};

use super::{ControllerCustody, GamepadGroup, GamepadInteraction};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
        toggle_control::{IconToggle, SwitchPresses},
    },
    panel_menus::{
        gaming_menu::gamepad_group::ControllerGroupNode, menu_routing::PanelMenusMessage,
    },
};

fn compositor_driving_toggle(controller_custody: ControllerCustody) -> IconToggle {
    IconToggle::new(
        "Compositor control",
        Phosphor::AppWindow(Weight::Regular),
        controller_custody,
        SwitchPresses {
            turning_on: "let this controller drive the compositor again",
            turning_off: "hand this controller to the focused window",
        },
    )
}

impl GamepadGroup {
    pub(super) fn compositor_driving_row(&self, slot: usize) -> GroupIndicator<'_> {
        GroupIndicator::toggle(
            compositor_driving_toggle(self.controller_custody(slot)),
            GamepadInteraction::ToggleCompositorDriving { slot },
        )
        .with_hover_card(Box::new(move |_| self.compositor_driving_hover_card(slot)))
    }

    fn compositor_driving_hover_card(&self, slot: usize) -> Vec<Section> {
        let (note_title, note_body) = match self.controller_custody(slot) {
            ControllerCustody::Compositor => (
                "Driving the compositor",
                "Buttons and sticks focus and move windows, whatever window has focus. Turn this \
                 off before playing a game: the controller then belongs to the focused window \
                 again.",
            ),
            ControllerCustody::HandedOver => (
                "Handed to the focused window",
                "Controllers start out belonging to the focused window, so games keep their \
                 input. Turn this on to focus and move windows with this controller; the choice \
                 is remembered for this controller.",
            ),
        };
        vec![Section::new(
            note_title,
            SectionWidget::paragraph(note_body),
        )]
    }
}

pub struct CompositorDrivingRow<'model> {
    pub group: ControllerGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for CompositorDrivingRow<'model> {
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
