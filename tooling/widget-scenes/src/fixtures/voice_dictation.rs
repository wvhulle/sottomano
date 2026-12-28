use chrono::{TimeZone, Utc};
use notulist_dictation_proxy::{
    BoundKey, BufferStageReport, ChosenLanguage, CleanupStageReport, DecodeStageReport,
    DictationEngine, DictationPhase, DictationShortcut, EngineState, FilterStageReport,
    GateStageReport, InferenceTickReport, KeyCombination, KeyGesture, KeyModifier,
    LanguageStageReport, OutputProblem, PipelineActivity, PipelineStage, ReconcileStageReport,
    ShortcutAction, ShortcutBinding, ShortcutHint,
};
use sottomano_panel_menus::{
    panel_bars::top_bar::TopBarMessage, panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{ChildEvent, KeyedChildEvent},
    unit_switch::UnitSwitchMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::voice_dictation_indicators::VoiceDictationIndicatorKey,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::TopEndMenuKey},
};
use sottomano_system_readings::{
    systemd_units_journal::unit_active_state::{UnitActiveState, UnitActivity},
    voice_dictation_input::{
        huggingface_model_card::{HuggingFaceModelCard, ModelCardData},
        notulist_dbus_dictation::NotulistDictation,
        notulist_dbus_engine::NotulistEngine,
        notulist_dbus_output_problems::NotulistOutputProblems,
        notulist_dbus_pipeline_activity::NotulistPipeline,
    },
};
use sottomano_toml_config::{Config, screen_edges::Position};
use sottomano_top_end_zone::{
    TopEndMessage,
    media_menu::{
        menu_routing::MediaMenuMessage,
        voice_dictation_group::{VoiceDictationMessage, VoiceIndicatorMessage},
    },
};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

fn indicator_message(
    key: VoiceDictationIndicatorKey,
    message: VoiceIndicatorMessage,
) -> VoiceDictationMessage {
    VoiceDictationMessage::Indicator(KeyedChildEvent {
        key,
        event: ChildEvent::Node(message),
    })
}

fn media_message(message: VoiceDictationMessage) -> PanelMenusMessage {
    PanelMenusMessage::Top(TopBarMessage::End(TopEndMessage::Media(
        MediaMenuMessage::VoiceDictation(message),
    )))
}

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: MenuPath::from(TopEndMenuKey::Media),
        position: Position::Top,
        families: vec![IndicatorGroupFamily::VoiceDictation],
        messages: dictation_indicators()
            .into_iter()
            .map(media_message)
            .collect(),
    }
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}

fn dictation_indicators() -> [VoiceDictationMessage; 5] {
    [
        VoiceDictationMessage::SpeechRuntime(UnitSwitchMessage::ActiveState(Ok(UnitActiveState {
            activity: UnitActivity::Running,
        }))),
        VoiceDictationMessage::Dictation(Ok(NotulistDictation {
            phase: DictationPhase::Listening,
            shortcut_hints: vec![
                ShortcutHint {
                    shortcut: DictationShortcut::DictationKey,
                    gesture: KeyGesture::Tap,
                    action: ShortcutAction::StopDictation,
                },
                ShortcutHint {
                    shortcut: DictationShortcut::DiscardKey,
                    gesture: KeyGesture::Tap,
                    action: ShortcutAction::DiscardDictation,
                },
            ],
            bound_shortcuts: vec![
                ShortcutBinding {
                    shortcut: DictationShortcut::DictationKey,
                    bound_key: BoundKey::Combination(KeyCombination {
                        modifiers: vec![KeyModifier::Super],
                        key: "v".to_owned(),
                    }),
                },
                ShortcutBinding {
                    shortcut: DictationShortcut::DiscardKey,
                    bound_key: BoundKey::Combination(KeyCombination {
                        modifiers: vec![KeyModifier::Super, KeyModifier::Shift],
                        key: "v".to_owned(),
                    }),
                },
            ],
        })),
        VoiceDictationMessage::Engine(Box::new(Ok(NotulistEngine {
            engine: EngineState::SpeechModelReady(loaded_whisper_engine()),
        }))),
        indicator_message(
            VoiceDictationIndicatorKey::PipelineStage,
            VoiceIndicatorMessage::Pipeline(Ok(NotulistPipeline {
                activity: PipelineActivity {
                    stage: PipelineStage::Decoding,
                    last_tick: Some(latest_decoded_pass()),
                },
            })),
        ),
        indicator_message(
            VoiceDictationIndicatorKey::OutputProblems,
            VoiceIndicatorMessage::OutputProblems(Ok(NotulistOutputProblems {
                problems: vec![OutputProblem::TranscriptDiscardedWithoutTarget],
            })),
        ),
    ]
}

fn latest_decoded_pass() -> InferenceTickReport {
    InferenceTickReport {
        tick: 14,
        final_flush: false,
        buffer: BufferStageReport {
            buffered_secs: 6.8,
            sliding_mode: false,
            dropped_chunks: 0,
        },
        gate: GateStageReport::default(),
        language: LanguageStageReport {
            ran: true,
            elapsed_secs: 0.09,
            chosen_language: ChosenLanguage::Fixed {
                language_code: "en".to_owned(),
            },
            decided: true,
        },
        decode: DecodeStageReport {
            ran: true,
            elapsed_secs: 0.42,
            audio_secs: 6.8,
            text: "Remind me to water the tomatoes tonight.".to_owned(),
        },
        filter: FilterStageReport {
            ran: true,
            ..FilterStageReport::default()
        },
        reconcile: ReconcileStageReport {
            ran: true,
            confirmed_words: 7,
            appended_chars: 40,
            ..ReconcileStageReport::default()
        },
        cleanup: CleanupStageReport {
            ran: true,
            elapsed_secs: 0.03,
        },
    }
}

fn loaded_whisper_engine() -> DictationEngine {
    DictationEngine {
        model: "large-v3-turbo".to_owned(),
        model_path: "~/.local/share/notulist/ggml-large-v3-turbo-q5_0.bin".to_owned(),
        model_size: "547 MiB".to_owned(),
        model_repository: "ggerganov/whisper.cpp".to_owned(),
        model_license: "MIT".to_owned(),
        model_quantization: "q5_0".to_owned(),
        multilingual: true,
        languages: vec!["en".to_owned(), "es".to_owned(), "fr".to_owned()],
        speech_detection_model: "silero-v5".to_owned(),
        compute_device: "CUDA".to_owned(),
        compute_device_name: "NVIDIA GeForce RTX 3060".to_owned(),
        available_accelerators: vec!["CUDA".to_owned(), "Vulkan".to_owned()],
        inference_threads: 8,
        flash_attention: true,
        inference_runtime: "whisper.cpp".to_owned(),
        inference_runtime_version: "1.8.2".to_owned(),
        sample_rate_hz: 16_000,
        retranscribe_interval_secs: 0.5,
    }
}

pub fn on_hover() -> Vec<PanelMenusMessage> {
    vec![media_message(VoiceDictationMessage::ModelCard(Ok(
        whisper_model_card(),
    )))]
}

fn whisper_model_card() -> HuggingFaceModelCard {
    HuggingFaceModelCard {
        likes: 1668,
        pipeline_tag: "automatic-speech-recognition".to_owned(),
        library_name: String::new(),
        last_modified: Utc
            .with_ymd_and_hms(2024, 10, 29, 18, 25, 17)
            .single()
            .expect("the fixture timestamp is unambiguous"),
        card_data: ModelCardData {
            license: "mit".to_owned(),
        },
    }
}
