use std::time::Duration;

use iced::{Element, Subscription};
use notulist_client::DictationEngine;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::{DisplayUnit, Quantity},
};

use super::{VoiceDictationGroup, VoiceDictationSource};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        media_menu::voice_dictation_group::VoiceDictationGroupNode, menu_routing::PanelMenusMessage,
    },
};

fn runtime_configuration_rows(engine: &DictationEngine) -> impl Iterator<Item = LabeledValue> {
    [
        Some(engine.inference_threads)
            .filter(|threads| *threads > 0)
            .map(Quantity::count)
            .map(|thread_count| LabeledValue::new("Threads", thread_count)),
        Some(LabeledValue::new(
            "Flash attention",
            if engine.flash_attention { "on" } else { "off" },
        )),
        Some(engine.retranscribe_interval_secs)
            .filter(|interval_secs| interval_secs.is_finite() && *interval_secs > 0.0)
            .map(|interval_secs| ValueCell::Duration(Duration::from_secs_f64(interval_secs)))
            .map(|retranscribe_interval| {
                LabeledValue::new("Re-transcribe every", retranscribe_interval)
            }),
        Some(engine.sample_rate_hz)
            .filter(|sample_rate| *sample_rate > 0)
            .map(|sample_rate| Quantity::measured(f64::from(sample_rate), DisplayUnit::Hertz, 0))
            .map(|sample_rate| LabeledValue::new("Sample rate", sample_rate)),
    ]
    .into_iter()
    .flatten()
}

pub fn runtime_configuration_indicator(engine: &DictationEngine) -> GroupIndicator<'_> {
    GroupIndicator::glyph_only(
        "Runtime configuration",
        Phosphor::SlidersHorizontal(Weight::Regular).into(),
    )
    .with_hover_card(Box::new(move |_| runtime_configuration_hover_card(engine)))
}

pub fn runtime_configuration_hover_card(engine: &DictationEngine) -> Vec<Section> {
    vec![Section::new(
        "Settings",
        dictionary_table(runtime_configuration_rows(engine)),
    )]
}

impl VoiceDictationGroup {
    pub(super) fn runtime_configuration_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.loaded_engine()
            .map(|loaded| {
                runtime_configuration_indicator(loaded)
                    .with_hover_card(Box::new(move |_| {
                        self.engine
                            .hover_card_with(runtime_configuration_hover_card(loaded))
                    }))
                    .refreshed_by(Self::refreshed_from(VoiceDictationSource::Engine))
            })
            .into_iter()
            .collect()
    }
}

pub struct RuntimeConfigurationRow<'model> {
    pub group: VoiceDictationGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for RuntimeConfigurationRow<'model> {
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
