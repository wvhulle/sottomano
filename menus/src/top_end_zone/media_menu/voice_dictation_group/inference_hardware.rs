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
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_toml_config::Config;

use super::{
    INFERENCE_HARDWARE_NAME, VoiceReadings,
    speech_model::{NOTULIST_ENGINE_GLYPH, non_empty},
};
use crate::group_indicators::node_tree::{
    HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, NodeValue,
    PanelItem, PanelNode, PlacedReading,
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
    let device_rows: Vec<LabeledValue> = inference_hardware_rows(engine).collect();
    if device_rows.is_empty() {
        return Vec::new();
    }
    vec![Section::new("Devices", dictionary_table(device_rows))]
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

pub struct InferenceHardware {
    pub state: IndicatorState,
}

impl InferenceHardware {}

impl PanelNode for InferenceHardware {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, VoiceReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, VoiceReadings>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            readings: &'node VoiceReadings,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(&readings.engine).view(config, |_| Space::new().into())
        }

        fn icon_view<'node>(
            config: &Config,
            readings: &VoiceReadings,
        ) -> Element<'node, NodeStateMessage> {
            readings
                .loaded_engine()
                .map_or(
                    IconGlyph::from(NOTULIST_ENGINE_GLYPH),
                    inference_device_glyph,
                )
                .view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, input.reading))
                    .value(value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config, input.reading))
                .value(value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}

impl HoverCarded for InferenceHardware {
    type CardInput<'input> = PlacedReading<'input, VoiceReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(INFERENCE_HARDWARE_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = 'sections: {
            let Some(loaded) = readings.loaded_engine() else {
                break 'sections Vec::new();
            };
            readings
                .engine
                .hover_card_with(inference_hardware_hover_card(loaded))
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
