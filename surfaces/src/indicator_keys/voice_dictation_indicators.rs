use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::{
    Source,
    voice_dictation_input::{
        notulist_dbus_dictation::NotulistDictationSource,
        notulist_dbus_engine::NotulistEngineSource,
        notulist_dbus_interface_mismatch::NotulistInterfaceMismatchSource,
        notulist_dbus_output_problems::NotulistOutputProblemsSource,
        notulist_dbus_pipeline_activity::NotulistPipelineSource,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum VoiceDictationIndicatorKey {
    DictationPhase,
    InterfaceMismatch,
    PipelineStage,
    SpeechRuntime,
    SpeechModel,
    RuntimeConfiguration,
    InferenceHardware,
    OutputProblems,
}

impl Display for VoiceDictationIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            VoiceDictationIndicatorKey::DictationPhase => NotulistDictationSource::NAME,
            VoiceDictationIndicatorKey::InterfaceMismatch => NotulistInterfaceMismatchSource::NAME,
            VoiceDictationIndicatorKey::PipelineStage => NotulistPipelineSource::NAME,
            VoiceDictationIndicatorKey::SpeechRuntime => "Speech runtime",
            VoiceDictationIndicatorKey::SpeechModel => NotulistEngineSource::NAME,
            VoiceDictationIndicatorKey::RuntimeConfiguration => "Runtime configuration",
            VoiceDictationIndicatorKey::InferenceHardware => "Inference hardware",
            VoiceDictationIndicatorKey::OutputProblems => NotulistOutputProblemsSource::NAME,
        })
    }
}
