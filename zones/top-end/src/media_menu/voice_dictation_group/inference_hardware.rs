use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use notulist_dictation_proxy::{DictationEngine, InferenceDevice};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, NodeValue, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_keys::voice_dictation_indicators::VoiceDictationIndicatorKey,
};
use sottomano_system_readings::{
    Source, voice_dictation_input::notulist_dbus_engine::NotulistEngineSource,
};
use sottomano_toml_config::Config;

use super::{
    VoiceDictationGroup, VoiceDictationReadings, VoiceIndicatorMessage, loaded_engine_section,
    speech_model::non_empty,
};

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

fn inference_hardware_section(engine: &DictationEngine) -> SectionBody {
    let device_rows: Vec<LabeledValue> = inference_hardware_rows(engine).collect();
    if device_rows.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no inference devices reported".into()),
        };
    }
    SectionBody::from(dictionary_table(device_rows))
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

pub struct InferenceHardware {
    pub state: ChildState,
    pub sections: BTreeMap<InferenceHardwareSection, SectionNode<InferenceHardware>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InferenceHardwareSection {
    Devices,
}

impl Default for InferenceHardware {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                InferenceHardwareSection::Devices,
                SectionNode::<InferenceHardware>::listed(
                    NotulistEngineSource::NAME,
                    |_node, input, _config, _clock| {
                        input.engine.section(|engine| {
                            loaded_engine_section(engine, inference_hardware_section)
                        })
                    },
                ),
            )]),
        }
    }
}

impl Display for InferenceHardware {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        VoiceDictationIndicatorKey::InferenceHardware.fmt(formatter)
    }
}

impl Index<InferenceHardwareSection> for InferenceHardware {
    type Output = SectionNode<InferenceHardware>;

    fn index(&self, section: InferenceHardwareSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for InferenceHardware {
    type ChildKey = InferenceHardwareSection;
    type Child = SectionNode<InferenceHardware>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent VoiceDictationReadings;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = InferenceHardwareSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<VoiceDictationGroup> for InferenceHardware {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &VoiceDictationReadings, _clock: Clock) -> Presence {
        match input.loaded_engine() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }
    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Brain(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: &'node VoiceDictationReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, VoiceIndicatorMessage> {
        input
            .loaded_engine()
            .map_or(self.node_glyph(), inference_device_glyph)
            .view(config.theme.font.icon_size_px, text_color)
    }
    fn value<'node>(
        &'node self,
        input: &'node VoiceDictationReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, VoiceIndicatorMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(&input.engine).view(config, |_| Space::new().into()),
        )
    }
}
