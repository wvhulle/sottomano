use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
};

use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        media_menu::voice_dictation_group::VoiceDictationGroupNode, menu_routing::PanelMenusMessage,
    },
};
mod speech_runtime_sections;

use notulist_client::EngineState;
use sottomano_surfaces::hover_cards::hover_card_body::Section;

use self::speech_runtime_sections::{
    idle_runtime_glyph, speech_runtime_glyph, speech_runtime_sections,
};
use super::{VoiceDictationGroup, VoiceDictationInteraction, VoiceDictationSource};
use crate::group_indicators::{group_indicator::GroupIndicator, unit_switch::ServiceReadiness};

impl VoiceDictationGroup {
    pub(super) fn runtime_switch_rows(&self) -> Vec<GroupIndicator<'_>> {
        let runtime_glyph = self
            .loaded_engine()
            .map_or_else(idle_runtime_glyph, speech_runtime_glyph);
        let runtime_readiness = self
            .dictation
            .get()
            .map_or(ServiceReadiness::NotYetServing, |_| {
                ServiceReadiness::Serving
            });
        self.runtime
            .switch_indicator(runtime_readiness)
            .map(|switch_indicator| {
                switch_indicator
                    .with_glyph(runtime_glyph)
                    .wired_switch_indicator(VoiceDictationInteraction::RuntimePressed)
                    .with_hover_card(Box::new(move |_| self.runtime_hover_card()))
                    .refreshed_by(Self::refreshed_from(VoiceDictationSource::Engine))
            })
            .into_iter()
            .collect()
    }

    fn runtime_hover_card(&self) -> Vec<Section> {
        let runtime_sections = self
            .engine
            .sections_described_by(|sample| match &sample.engine {
                EngineState::SpeechModelReady(engine) => speech_runtime_sections(engine),
                EngineState::LoadingSpeechModel | EngineState::SpeechModelUnavailable(_) => {
                    Vec::new()
                }
            });
        let mut sections = self.runtime.hover_card(
            self.dictation
                .get()
                .map_or(ServiceReadiness::NotYetServing, |_| {
                    ServiceReadiness::Serving
                }),
        );
        sections.extend(runtime_sections);
        sections
    }
}

pub struct RuntimeSwitchRow<'model> {
    pub group: VoiceDictationGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for RuntimeSwitchRow<'model> {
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
