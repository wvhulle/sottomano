use std::time::Duration;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use notulist_client::DictationEngine;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::{DisplayUnit, Quantity},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_toml_config::Config;

use super::{RUNTIME_CONFIGURATION_NAME, VoiceReadings, VoiceRowInput};
use crate::group_indicators::node_tree::{
    IndicatorState, NodeAction, NodePlace, NodeStateMessage, NodeValue, PanelItem, PanelNode,
    Presence,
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

pub fn runtime_configuration_hover_card(engine: &DictationEngine) -> Vec<Section> {
    vec![Section::new(
        "Settings",
        dictionary_table(runtime_configuration_rows(engine)),
    )]
}

pub struct RuntimeConfiguration {
    pub state: IndicatorState,
}

impl RuntimeConfiguration {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(RUNTIME_CONFIGURATION_NAME)
    }

    pub fn presence(&self, readings: &VoiceReadings) -> Presence {
        match readings.loaded_engine() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    pub fn sections(&self, readings: &VoiceReadings) -> Vec<Section> {
        let Some(loaded) = readings.loaded_engine() else {
            return Vec::new();
        };
        readings
            .engine
            .hover_card_with(runtime_configuration_hover_card(loaded))
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(Phosphor::SlidersHorizontal(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value_view<'node>(
        &self,
        config: &'node Config,
        readings: &'node VoiceReadings,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(&readings.engine).view(config, |_| Space::new().into())
    }
}

impl PanelNode for RuntimeConfiguration {
    type Message = NodeStateMessage;
    type Input<'input> = VoiceRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: VoiceRowInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.value_view(config, input.readings))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config, input.readings))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.readings),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message).into()
    }
}
