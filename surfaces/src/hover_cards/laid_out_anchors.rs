use std::sync::Weak;

use corredo::popovers::NestedMenuOpenTrigger;
use iced::Rectangle;

use crate::{background_runtime::layer_surfaces::PanelEdge, hover_cards::HoverTarget};

#[derive(Debug, Clone)]
pub struct WidgetAnchor {
    pub target: HoverTarget,
    pub opening: NestedMenuOpenTrigger,
    pub anchor: Rectangle,
    pub visibility: AnchorVisibility,
    pub presence: Weak<()>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnchorVisibility {
    Visible,
    Hidden,
}

impl WidgetAnchor {
    #[must_use]
    pub fn widget_liveness(&self) -> WidgetLiveness {
        if self.presence.strong_count() > 0 {
            WidgetLiveness::Alive
        } else {
            WidgetLiveness::Dropped
        }
    }
}

struct AnchorOnOutput {
    edge: PanelEdge,
    widget_anchor: WidgetAnchor,
}

#[derive(Default)]
pub struct LaidOutAnchors {
    anchors: Vec<AnchorOnOutput>,
}

impl LaidOutAnchors {
    pub fn remember(&mut self, edge: &PanelEdge, widget_anchor: WidgetAnchor) {
        self.anchors.retain(|known| {
            known.edge.output != edge.output || known.widget_anchor.target != widget_anchor.target
        });
        self.anchors.push(AnchorOnOutput {
            edge: edge.clone(),
            widget_anchor,
        });
    }

    #[must_use]
    pub fn live_anchor_edge(&self, output: &str, target: &HoverTarget) -> Option<&PanelEdge> {
        self.anchors
            .iter()
            .find(|known| {
                known.edge.output == output
                    && known.widget_anchor.target == *target
                    && known.widget_anchor.widget_liveness() == WidgetLiveness::Alive
            })
            .map(|known| &known.edge)
    }

    fn remembered_widget_anchor(
        &self,
        output: &str,
        target: &HoverTarget,
    ) -> Option<&WidgetAnchor> {
        self.anchors
            .iter()
            .find(|known| known.edge.output == output && known.widget_anchor.target == *target)
            .map(|known| &known.widget_anchor)
    }

    #[must_use]
    pub fn anchor_bounds(&self, output: &str, target: &HoverTarget) -> Option<Rectangle> {
        self.remembered_widget_anchor(output, target)
            .map(|widget_anchor| widget_anchor.anchor)
    }

    #[must_use]
    pub fn widget_presence(&self, output: &str, target: &HoverTarget) -> Option<Weak<()>> {
        self.remembered_widget_anchor(output, target)
            .map(|widget_anchor| widget_anchor.presence.clone())
    }

    #[must_use]
    pub fn anchored_widget_liveness(&self, output: &str, target: &HoverTarget) -> WidgetLiveness {
        self.remembered_widget_anchor(output, target)
            .map_or(WidgetLiveness::Dropped, WidgetAnchor::widget_liveness)
    }

    #[must_use]
    pub fn menu_handles_on(&self, output: &str) -> Vec<Rectangle> {
        self.anchors
            .iter()
            .filter(|known| {
                known.edge.output == output
                    && known.widget_anchor.opening == NestedMenuOpenTrigger::Press
                    && known.widget_anchor.widget_liveness() == WidgetLiveness::Alive
            })
            .map(|known| known.widget_anchor.anchor)
            .collect()
    }

    pub fn forget_output(&mut self, output: &str) {
        self.anchors.retain(|known| known.edge.output != output);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetLiveness {
    Alive,
    Dropped,
}
