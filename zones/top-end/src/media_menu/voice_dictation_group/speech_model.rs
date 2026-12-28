use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use notulist_dictation_proxy::{
    DictationEngine, EngineState, ModelLoadError, ModelOrigin, SpokenLanguages,
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        ChildEvent, ChildState, IndicatorNode, NodeAction, NodeValue, Presence, SectionNode,
        panel_node::PanelNode,
    },
    huggingface_hub_sections::hugging_face_model_card_section,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_keys::voice_dictation_indicators::VoiceDictationIndicatorKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    Source,
    voice_dictation_input::{
        huggingface_model_card::HuggingFaceModelCardSource,
        notulist_dbus_engine::{NotulistEngine, NotulistEngineSource},
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{VoiceDictationGroup, VoiceDictationReadings, VoiceIndicatorMessage};

fn engine_look(engine: &EngineState) -> StatusLook {
    match engine {
        EngineState::LoadingSpeechModel => StatusLook {
            activity: Activity::Pending,
            ..StatusLook::default()
        },
        EngineState::SpeechModelReady(_) => StatusLook::default(),
        EngineState::SpeechModelUnavailable(_) => StatusLook {
            activity: Activity::Off,
            severity: Severity::Critical,
        },
    }
}

const HUGGING_FACE_SITE: &str = "https://huggingface.co";

pub(super) const NOTULIST_ENGINE_GLYPH: Phosphor = Phosphor::Brain(Weight::Regular);

fn notulist_engine_section(speech: &NotulistEngine) -> SectionBody {
    match &speech.engine {
        EngineState::LoadingSpeechModel => {
            SectionBody::from(dictionary_table([LabeledValue::new("Model", "loading")]))
        }
        EngineState::SpeechModelReady(engine) => {
            SectionBody::from(dictionary_table(model_rows(engine)))
        }
        EngineState::SpeechModelUnavailable(load_error) => SectionBody::from(dictionary_table(
            [LabeledValue::new("Problem", "No model")]
                .into_iter()
                .chain(model_load_error_rows(load_error)),
        )),
    }
}

fn model_rows(engine: &DictationEngine) -> impl Iterator<Item = LabeledValue> {
    [
        non_empty(&engine.model).map(|speech_model| LabeledValue::new("Model", speech_model)),
        non_empty(&engine.model_size).map(|model_size| LabeledValue::new("Size", model_size)),
        Some(LabeledValue::new(
            "Languages",
            SpokenLanguages::from(engine).to_string(),
        )),
        non_empty(&engine.speech_detection_model)
            .map(|detection_model| LabeledValue::new("Speech detection", detection_model)),
        non_empty(&engine.model_path).map(|model_file| LabeledValue::new("File", model_file)),
        match ModelOrigin::from(engine) {
            ModelOrigin::HuggingFaceRepository(repository) => Some(LabeledValue::new(
                "Repository",
                ValueCell::BrandedLink {
                    url: format!("{HUGGING_FACE_SITE}/{repository}"),
                    label: repository,
                    glyph: SimpleIcon::HuggingFace.into(),
                },
            )),
            ModelOrigin::LocalFile => None,
        },
        non_empty(&engine.model_license)
            .map(|model_license| LabeledValue::new("License", model_license)),
        non_empty(&engine.model_quantization)
            .map(|model_quantization| LabeledValue::new("Quantization", model_quantization)),
    ]
    .into_iter()
    .flatten()
}

pub fn model_load_error_rows(load_error: &ModelLoadError) -> Vec<LabeledValue> {
    let field_rows = match load_error {
        ModelLoadError::ConfiguredModelFileMissing { role, path } => vec![
            LabeledValue::new("Role", role.to_string()),
            LabeledValue::new("Path", path.clone()),
        ],
        ModelLoadError::ModelNameNotInCatalogue {
            role,
            model,
            known_models,
        } => vec![
            LabeledValue::new("Role", role.to_string()),
            LabeledValue::new("Model", model.clone()),
            LabeledValue::new("Known models", known_models.join(", ")),
        ],
        ModelLoadError::ModelDownloadIncomplete { role, url } => vec![
            LabeledValue::new("Role", role.to_string()),
            LabeledValue::new("URL", url.clone()),
        ],
        ModelLoadError::ModelCacheNotWritable { role } => {
            vec![LabeledValue::new("Role", role.to_string())]
        }
        ModelLoadError::DownloadedModelChecksumMismatch {
            role,
            url,
            expected,
            actual,
        } => vec![
            LabeledValue::new("Role", role.to_string()),
            LabeledValue::new("URL", url.clone()),
            LabeledValue::new("Expected SHA-256", expected.clone()),
            LabeledValue::new("Actual SHA-256", actual.clone()),
        ],
        ModelLoadError::ModelPathNotUtf8
        | ModelLoadError::ModelPathOrPromptContainsNulByte
        | ModelLoadError::WhisperRejectedModelFile
        | ModelLoadError::WhisperRejectedSpeechDetectionModel
        | ModelLoadError::DecodingStateNotAllocated
        | ModelLoadError::OnnxRuntimeRejectedModel
        | ModelLoadError::WarmUpPassInterrupted(_)
        | ModelLoadError::ModelLoaderStoppedWithoutResult => Vec::new(),
    };
    field_rows
        .into_iter()
        .chain([LabeledValue::new("Details", load_error.to_string())])
        .collect()
}

pub fn non_empty(text: &str) -> Option<&str> {
    Some(text).filter(|text| !text.is_empty())
}

pub struct SpeechModel {
    pub state: ChildState,
    pub sections: BTreeMap<SpeechModelSection, SectionNode<SpeechModel>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeechModelSection {
    Engine,
    ModelCard,
}

impl Default for SpeechModel {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    SpeechModelSection::Engine,
                    SectionNode::<SpeechModel>::listed(
                        NotulistEngineSource::NAME,
                        |_node, input, _config, _clock| {
                            input.engine.section(notulist_engine_section)
                        },
                    ),
                ),
                (
                    SpeechModelSection::ModelCard,
                    SectionNode::<SpeechModel>::listed(
                        HuggingFaceModelCardSource::NAME,
                        |_node, input, _config, _clock| {
                            input.model_card.section(hugging_face_model_card_section)
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for SpeechModel {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        VoiceDictationIndicatorKey::SpeechModel.fmt(formatter)
    }
}

impl Index<SpeechModelSection> for SpeechModel {
    type Output = SectionNode<SpeechModel>;

    fn index(&self, section: SpeechModelSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for SpeechModel {
    type ChildKey = SpeechModelSection;
    type Child = SectionNode<SpeechModel>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent VoiceDictationReadings;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = SpeechModelSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<VoiceDictationGroup> for SpeechModel {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &VoiceDictationReadings, _clock: Clock) -> Presence {
        NodeValue::from(&input.engine).presence(|speech| match speech.engine {
            EngineState::LoadingSpeechModel => Presence::Unlisted,
            EngineState::SpeechModelReady(_) | EngineState::SpeechModelUnavailable(_) => {
                Presence::Listed
            }
        })
    }
    fn icon<'node>(
        &'node self,
        input: &'node VoiceDictationReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, VoiceIndicatorMessage> {
        let size = config.theme.font.icon_size_px;
        let Some(speech) = input.engine.get() else {
            return IconGlyph::from(NOTULIST_ENGINE_GLYPH).view(size, text_color);
        };
        let glyph = match &speech.engine {
            EngineState::SpeechModelReady(engine) if !engine.model_repository.is_empty() => {
                IconGlyph::from(SimpleIcon::HuggingFace)
            }
            EngineState::SpeechModelReady(_)
            | EngineState::LoadingSpeechModel
            | EngineState::SpeechModelUnavailable(_) => IconGlyph::from(NOTULIST_ENGINE_GLYPH),
        };
        status_glyph(glyph, engine_look(&speech.engine), size)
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

    fn reading_changed(
        &mut self,
        input: &VoiceDictationReadings,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<VoiceIndicatorMessage>> {
        match input.engine.get() {
            Some(speech) => self.state.indicator_mut().observed(
                engine_look(&speech.engine).severity,
                config,
                clock,
            ),
            None => NodeAction::None,
        }
    }
}
