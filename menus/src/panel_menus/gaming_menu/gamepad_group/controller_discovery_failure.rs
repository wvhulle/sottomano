use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::{Section, SectionWidget, hover_card_source_delivery::HoverCard},
    shell_theme::status_look::Activity,
};
use sottomano_system_readings::delivery_cadence_drivers::ChangeWatchFailure;
use sottomano_toml_config::severity::Severity;

use super::{ControllerDiscoveryNode, GamepadGroup};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub(super) const CONTROLLER_DISCOVERY_GROUP: &str = "controller_discovery";

#[derive(Debug, Default)]
pub(super) enum ControllerDiscovery {
    #[default]
    Watching,
    Failed(ChangeWatchFailure),
}

pub(super) struct ControllerDiscoveryFailureIndicator<'failure> {
    discovery_failure: &'failure ChangeWatchFailure,
}

impl<'failure> ControllerDiscoveryFailureIndicator<'failure> {
    pub(super) fn indicator(self) -> GroupIndicator<'failure> {
        GroupIndicator::glyph_only(
            "Controller discovery",
            Phosphor::GameController(Weight::Regular).into(),
        )
        .with_activity(Activity::Off)
        .with_severity(Severity::Critical)
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled("failed".to_owned()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    fn hover_card(&self) -> Vec<Section> {
        vec![
            Section::new(
                "Error",
                SectionWidget::paragraph(self.discovery_failure.to_string()),
            ),
            Section::new(
                "Hotplug",
                SectionWidget::paragraph(
                    "New or removed controllers are not noticed until the panel restarts.",
                ),
            ),
        ]
    }
}

impl GamepadGroup {
    pub(super) fn controller_discovery_failure_indicator(
        &self,
    ) -> Option<ControllerDiscoveryFailureIndicator<'_>> {
        match &self.controller_discovery {
            ControllerDiscovery::Failed(discovery_failure) => {
                Some(ControllerDiscoveryFailureIndicator { discovery_failure })
            }
            ControllerDiscovery::Watching => None,
        }
    }
}

pub struct ControllerDiscoveryRow<'model> {
    pub group: ControllerDiscoveryNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for ControllerDiscoveryRow<'model> {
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
