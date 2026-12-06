use notulist_client::{DictationEngine, EngineState, ModelLoadError};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    SnapshotSource,
    voice_dictation_input::{
        huggingface_model_card::HuggingFaceModelCard, notulist_dbus_engine::NotulistEngine,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{VoiceDictationGroup, VoiceDictationMessage, VoiceDictationSource};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::NodeIcon,
        panel_node::{ErasedNode, Held, Indicator, PanelNode, Presence, Refresh, SharedSource},
    },
    panel_menus::{
        media_menu::voice_dictation_group::VoiceDictationInteraction,
        menu_routing::PanelMenusMessage,
        services_menu::llama_server_group::huggingface_hub_sections::hugging_face_model_card_sections,
    },
};

const HUGGING_FACE_SITE: &str = "https://huggingface.co";

pub(crate) const NOTULIST_ENGINE_FALLBACK_GLYPH: IconGlyph =
    IconGlyph::Phosphor(Phosphor::Brain(Weight::Regular));

pub fn notulist_engine_hover_card(speech: &NotulistEngine) -> Vec<Section> {
    match &speech.engine {
        EngineState::LoadingSpeechModel => {
            vec![Section::new(
                "Status",
                dictionary_table([LabeledValue::new("Model", "loading")]),
            )]
        }
        EngineState::SpeechModelReady(engine) => {
            vec![Section::new("Model", dictionary_table(model_rows(engine)))]
        }
        EngineState::SpeechModelUnavailable(load_error) => vec![Section::new(
            "Error",
            dictionary_table(
                [LabeledValue::new("Problem", "No model")]
                    .into_iter()
                    .chain(model_load_error_rows(load_error)),
            ),
        )],
    }
}

fn model_rows(engine: &DictationEngine) -> impl Iterator<Item = LabeledValue> {
    [
        non_empty(&engine.model).map(|speech_model| LabeledValue::new("Model", speech_model)),
        non_empty(&engine.model_size).map(|model_size| LabeledValue::new("Size", model_size)),
        Some(LabeledValue::new("Languages", spoken_languages(engine))),
        non_empty(&engine.speech_detection_model)
            .map(|detection_model| LabeledValue::new("Speech detection", detection_model)),
        non_empty(&engine.model_path).map(|model_file| LabeledValue::new("File", model_file)),
        non_empty(&engine.model_repository).map(|repository| {
            LabeledValue::new(
                "Repository",
                ValueCell::BrandedLink {
                    label: repository.to_owned(),
                    url: format!("{HUGGING_FACE_SITE}/{repository}"),
                    glyph: SimpleIcon::HuggingFace.into(),
                },
            )
        }),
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
        ModelLoadError::SpokenLanguagesNotUnderstoodByModel { model, languages } => vec![
            LabeledValue::new("Model", model.clone()),
            LabeledValue::new("Languages", languages.join(", ")),
        ],
        ModelLoadError::InferenceRuntimeNotCompiledIn {
            model,
            runtime,
            cargo_feature,
        } => vec![
            LabeledValue::new("Model", model.clone()),
            LabeledValue::new("Runtime", runtime.clone()),
            LabeledValue::new("Cargo feature", cargo_feature.clone()),
        ],
        ModelLoadError::ConfigOptionUnsupportedByRuntime {
            runtime,
            option,
            config_table,
        } => vec![
            LabeledValue::new("Runtime", runtime.clone()),
            LabeledValue::new("Option", option.clone()),
            LabeledValue::new("Config table", config_table.clone()),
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

fn spoken_languages(engine: &DictationEngine) -> String {
    match (engine.languages.is_empty(), engine.multilingual) {
        (false, _) => engine.languages.join(", "),
        (true, true) => "any".to_owned(),
        (true, false) => "en".to_owned(),
    }
}

pub struct SpeechModel<'model> {
    pub voice: &'model VoiceDictationGroup,
}

impl<'model> PanelNode<'model> for SpeechModel<'model> {
    type Message = VoiceDictationMessage;
    type Interaction = VoiceDictationInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(NotulistEngine::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(match self.voice.engine.get().map(|speech| &speech.engine) {
            Some(EngineState::SpeechModelReady(engine)) if !engine.model_repository.is_empty() => {
                SimpleIcon::HuggingFace.into()
            }
            Some(_) | None => Phosphor::Brain(Weight::Regular).into(),
        })
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let voice = self.voice;
        voice
            .engine
            .sections_described_by(notulist_engine_hover_card)
            .into_iter()
            .chain(
                voice
                    .model_card
                    .sections_described_by(hugging_face_model_card_sections),
            )
            .map(ErasedNode::from)
            .chain(voice.model_repository().map(|repository| {
                SharedSource::listed(HuggingFaceModelCard::NAME, move || {
                    snapshot_subscription::<HuggingFaceModelCard>(repository.clone())
                        .map(VoiceDictationMessage::ModelCardFetched)
                        .map(PanelMenusMessage::from)
                })
            }))
            .collect()
    }
}

impl<'model> Indicator<'model> for SpeechModel<'model> {
    type Reading = NotulistEngine;

    fn reading(&self) -> Held<'model, NotulistEngine> {
        Held::from(&self.voice.engine)
    }

    fn listed(&self, speech: &'model NotulistEngine) -> Presence {
        match speech.engine {
            EngineState::LoadingSpeechModel => Presence::Unlisted,
            EngineState::SpeechModelReady(_) | EngineState::SpeechModelUnavailable(_) => {
                Presence::Listed
            }
        }
    }

    fn alert(
        &self,
        speech: &'model NotulistEngine,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            NotulistEngine::NAME,
            match &speech.engine {
                EngineState::LoadingSpeechModel => StatusLook {
                    activity: Activity::Pending,
                    ..StatusLook::default()
                },
                EngineState::SpeechModelReady(_) => StatusLook::default(),
                EngineState::SpeechModelUnavailable(_) => StatusLook {
                    activity: Activity::Off,
                    severity: Severity::Critical,
                },
            },
        )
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

impl VoiceDictationGroup {
    pub(super) fn model_repository(&self) -> Option<String> {
        self.loaded_engine()
            .map(|engine| engine.model_repository.clone())
            .filter(|repository| !repository.is_empty())
    }
}
