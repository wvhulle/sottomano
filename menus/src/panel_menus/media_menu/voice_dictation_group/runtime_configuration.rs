use std::time::Duration;

use notulist_client::DictationEngine;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::{DisplayUnit, Quantity},
};
use sottomano_toml_config::Config;

use super::{VoiceDictationGroup, VoiceDictationSource};
use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
    },
    panel_menus::media_menu::voice_dictation_group::{
        EngineState, NotulistEngine, VoiceDictationInteraction, VoiceDictationMessage,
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

pub fn runtime_configuration_hover_card(engine: &DictationEngine) -> Vec<Section> {
    vec![Section::new(
        "Settings",
        dictionary_table(runtime_configuration_rows(engine)),
    )]
}

pub struct RuntimeConfiguration<'model> {
    pub voice: &'model VoiceDictationGroup,
}

impl<'model> PanelNode<'model> for RuntimeConfiguration<'model> {
    type Message = VoiceDictationMessage;
    type Interaction = VoiceDictationInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Runtime configuration")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::SlidersHorizontal(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let Some(loaded) = self.voice.loaded_engine() else {
            return Vec::new();
        };
        self.voice
            .engine
            .hover_card_with(runtime_configuration_hover_card(loaded))
    }
}

impl<'model> Indicator<'model> for RuntimeConfiguration<'model> {
    type Reading = NotulistEngine;

    fn reading(&self) -> Held<'model, NotulistEngine> {
        Held::from(&self.voice.engine).unlisted_while_absent()
    }

    fn listed(&self, speech: &'model NotulistEngine) -> Presence {
        match speech.engine {
            EngineState::SpeechModelReady(_) => Presence::Listed,
            EngineState::LoadingSpeechModel | EngineState::SpeechModelUnavailable(_) => {
                Presence::Unlisted
            }
        }
    }

    fn refresh(
        &self,
        _config: &Config,
    ) -> Refresh<VoiceDictationMessage, VoiceDictationInteraction> {
        Refresh::Interaction(VoiceDictationGroup::refreshed_from(
            VoiceDictationSource::Engine,
        ))
    }
}
