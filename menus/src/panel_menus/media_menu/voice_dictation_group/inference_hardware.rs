use notulist_client::DictationEngine;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
};
use sottomano_toml_config::Config;

use super::{VoiceDictationGroup, speech_model::NOTULIST_ENGINE_FALLBACK_GLYPH};
use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
    },
    panel_menus::media_menu::voice_dictation_group::{
        EngineState, NotulistEngine, VoiceDictationInteraction, VoiceDictationMessage,
        VoiceDictationSource, speech_model::non_empty,
    },
};

impl From<&DictationEngine> for InferenceDevice {
    fn from(engine: &DictationEngine) -> Self {
        let backend = engine.compute_device.as_str();
        let device_name = engine.compute_device_name.as_str();
        let mentions = |vendor_words: &[&str]| {
            vendor_words
                .iter()
                .any(|vendor_word| device_name.contains(vendor_word))
        };
        if backend.starts_with("CUDA") || mentions(&["NVIDIA", "GeForce"]) {
            InferenceDevice::NvidiaGpu
        } else if backend.starts_with("Metal") {
            InferenceDevice::AppleGpu
        } else if mentions(&["AMD", "Radeon"]) {
            InferenceDevice::AmdGpu
        } else if mentions(&["Intel"]) {
            InferenceDevice::IntelGpu
        } else if device_name.is_empty() {
            InferenceDevice::Processor
        } else {
            InferenceDevice::OtherGpu
        }
    }
}

fn inference_hardware_rows(engine: &DictationEngine) -> impl Iterator<Item = LabeledValue> {
    [
        non_empty(&engine.compute_device)
            .map(|compute_device| LabeledValue::new("Device", compute_device)),
        non_empty(&engine.compute_device_name).map(|gpu_name| LabeledValue::new("GPU", gpu_name)),
        Some(engine.available_accelerators.join(", "))
            .filter(|joined| !joined.is_empty())
            .map(|accelerator_list| LabeledValue::new("Accelerators", accelerator_list)),
    ]
    .into_iter()
    .flatten()
}

pub fn inference_hardware_hover_card(engine: &DictationEngine) -> Vec<Section> {
    vec![Section::new(
        "Devices",
        dictionary_table(inference_hardware_rows(engine)),
    )]
}

fn inference_device_glyph(engine: &DictationEngine) -> IconGlyph {
    match InferenceDevice::from(engine) {
        InferenceDevice::NvidiaGpu => SimpleIcon::NVIDIA.into(),
        InferenceDevice::AppleGpu => SimpleIcon::Apple.into(),
        InferenceDevice::AmdGpu => SimpleIcon::AMD.into(),
        InferenceDevice::IntelGpu => SimpleIcon::Intel.into(),
        InferenceDevice::OtherGpu => Phosphor::GraphicsCard(Weight::Regular).into(),
        InferenceDevice::Processor => Phosphor::Cpu(Weight::Regular).into(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InferenceDevice {
    NvidiaGpu,
    AppleGpu,
    AmdGpu,
    IntelGpu,
    OtherGpu,
    Processor,
}

pub struct InferenceHardware<'model> {
    pub voice: &'model VoiceDictationGroup,
}

impl<'model> PanelNode<'model> for InferenceHardware<'model> {
    type Message = VoiceDictationMessage;
    type Interaction = VoiceDictationInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Inference hardware")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(
            self.voice
                .loaded_engine()
                .map_or(NOTULIST_ENGINE_FALLBACK_GLYPH, inference_device_glyph),
        )
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let Some(loaded) = self.voice.loaded_engine() else {
            return Vec::new();
        };
        self.voice
            .engine
            .hover_card_with(inference_hardware_hover_card(loaded))
    }
}

impl<'model> Indicator<'model> for InferenceHardware<'model> {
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
