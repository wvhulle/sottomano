use notulist_client::DictationEngine;
use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
};

use super::{VoiceDictationGroup, VoiceDictationSource, speech_model_indicator::non_empty};
use crate::group_indicators::group_indicator::GroupIndicator;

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

pub fn inference_hardware_indicator(engine: &DictationEngine) -> GroupIndicator<'_> {
    GroupIndicator::glyph_only("Inference hardware", inference_device_glyph(engine))
        .with_hover_card(Box::new(move |_| inference_hardware_hover_card(engine)))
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

impl VoiceDictationGroup {
    pub(super) fn inference_hardware_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.loaded_engine()
            .map(|loaded| {
                inference_hardware_indicator(loaded)
                    .with_hover_card(Box::new(move |_| {
                        self.engine
                            .hover_card_with(inference_hardware_hover_card(loaded))
                    }))
                    .refreshed_by(Self::refreshed_from(VoiceDictationSource::Engine))
            })
            .into_iter()
            .collect()
    }
}
