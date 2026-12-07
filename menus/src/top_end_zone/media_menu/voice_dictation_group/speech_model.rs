use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use notulist_client::{DictationEngine, EngineState, ModelLoadError};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    SnapshotSource, voice_dictation_input::notulist_dbus_engine::NotulistEngine,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::VoiceReadings;
use crate::{
    bottom_end_zone::services_menu::llama_server_group::huggingface_hub_sections::hugging_face_model_card_sections,
    group_indicators::{
        indicator_alert::NodeAlert,
        node_tree::{
            CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
            NodeValue, PanelItem, PanelNode,
        },
    },
};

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

pub struct SpeechModel {
    pub state: IndicatorState,
}

impl SpeechModel {
    pub fn alert(speech: &NotulistEngine) -> NodeAlert<NodeStateMessage> {
        NodeAlert::from(engine_look(&speech.engine))
    }
}

impl PanelNode for SpeechModel {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent VoiceReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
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
            let size = config.theme.font.icon_size_px;
            let Some(speech) = readings.engine.get() else {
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

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, from_parent))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, from_parent))
                .value(value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for SpeechModel {
    fn name(&self) -> NodeName {
        NodeName::fixed(NotulistEngine::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let readings = from_parent;
        let sections: Vec<Section> = {
            readings
                .engine
                .sections_described_by(notulist_engine_hover_card)
                .into_iter()
                .chain(
                    readings
                        .model_card
                        .sections_described_by(hugging_face_model_card_sections),
                )
                .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
