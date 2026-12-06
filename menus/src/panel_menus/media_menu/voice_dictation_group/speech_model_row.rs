use iced::{Element, Subscription};
use notulist_client::{DictationEngine, EngineState, ModelLoadError};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::{LabeledValue, ValueCell},
    },
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    SnapshotSource,
    voice_dictation_input::{
        huggingface_model_card::HuggingFaceModelCard, notulist_dbus_engine::NotulistEngine,
    },
};
use sottomano_toml_config::severity::Severity;

use super::{VoiceDictationGroup, VoiceDictationMessage, VoiceDictationSource};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh, PanelVisibility},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        media_menu::voice_dictation_group::VoiceDictationGroupNode,
        menu_routing::PanelMenusMessage,
        services_menu::llama_server_group::huggingface_hub_sections::hugging_face_model_card_sections,
    },
};

const HUGGING_FACE_SITE: &str = "https://huggingface.co";

pub(crate) const NOTULIST_ENGINE_FALLBACK_GLYPH: IconGlyph =
    IconGlyph::Phosphor(Phosphor::Brain(Weight::Regular));

pub fn notulist_engine_indicator(speech: &NotulistEngine) -> GroupIndicator<'_> {
    let glyph: IconGlyph = match &speech.engine {
        EngineState::SpeechModelReady(engine) if !engine.model_repository.is_empty() => {
            SimpleIcon::HuggingFace.into()
        }
        EngineState::SpeechModelReady(_)
        | EngineState::LoadingSpeechModel
        | EngineState::SpeechModelUnavailable(_) => Phosphor::Brain(Weight::Regular).into(),
    };
    let state = match &speech.engine {
        EngineState::LoadingSpeechModel => StatusLook {
            activity: Activity::Pending,
            ..StatusLook::default()
        },
        EngineState::SpeechModelReady(_) => StatusLook::default(),
        EngineState::SpeechModelUnavailable(_) => StatusLook {
            activity: Activity::Off,
            severity: Severity::Critical,
        },
    };
    let panel_visibility = if matches!(speech.engine, EngineState::LoadingSpeechModel) {
        PanelVisibility::Hidden
    } else {
        PanelVisibility::Shown
    };
    GroupIndicator::glyph_only(NotulistEngine::NAME, glyph)
        .with_status_look(state)
        .with_panel_visibility(panel_visibility)
        .with_hover_card(Box::new(move |_| notulist_engine_hover_card(speech)))
}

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

impl VoiceDictationGroup {
    pub(super) fn speech_model_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.engine
            .indicator_rows(
                |held_snapshot| notulist_engine_indicator(held_snapshot).when_shown(),
                NOTULIST_ENGINE_FALLBACK_GLYPH,
            )
            .into_iter()
            .map(|row| self.engine_indicator(row))
            .collect()
    }

    fn engine_indicator<'view>(
        &'view self,
        engine_row: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        let engine_indicator = engine_row
            .with_hover_card(Box::new(move |_| {
                let mut sections = self
                    .engine
                    .sections_described_by(notulist_engine_hover_card);
                sections.extend(
                    self.model_card
                        .sections_described_by(hugging_face_model_card_sections),
                );
                sections
            }))
            .refreshed_by(Self::refreshed_from(VoiceDictationSource::Engine));
        match self.model_repository() {
            Some(repository) => {
                engine_indicator.with_section_source::<HuggingFaceModelCard>(move |_| {
                    snapshot_subscription::<HuggingFaceModelCard>(repository.clone())
                        .map(VoiceDictationMessage::ModelCardFetched)
                        .map(PanelMenusMessage::from)
                })
            }
            None => engine_indicator,
        }
    }

    fn model_repository(&self) -> Option<String> {
        self.loaded_engine()
            .map(|engine| engine.model_repository.clone())
            .filter(|repository| !repository.is_empty())
    }
}

pub struct SpeechModelRow<'model> {
    pub group: VoiceDictationGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for SpeechModelRow<'model> {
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
