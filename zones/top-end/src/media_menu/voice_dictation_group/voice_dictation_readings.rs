use notulist_dictation_proxy::{DictationEngine, EngineState, ModelOrigin};
use sottomano_panel_nodes::group_indicators::{node_tree::BusLink, unit_switch::UnitSwitch};
use sottomano_surfaces::hover_cards::{
    hover_card_body::{Caption, SectionBody, SectionContent},
    latest_source_value::LatestSourceValue,
};
use sottomano_system_readings::{
    system_protocol_clients::dbus_desktop_buses::SessionBus,
    systemd_units_journal::{ScopedSystemdUnit, SystemdUnitScope},
    voice_dictation_input::{
        huggingface_model_card::HuggingFaceModelCardSource,
        notulist_dbus_dictation::NotulistDictationSource,
        notulist_dbus_engine::{NotulistEngine, NotulistEngineSource},
    },
};

use super::runtime_switch::SPEECH_RUNTIME;

const DICTATION_UNIT: &str = "notulist.service";

pub struct VoiceDictationReadings {
    pub dictation: LatestSourceValue<NotulistDictationSource>,
    pub engine: LatestSourceValue<NotulistEngineSource>,
    pub model_card: LatestSourceValue<HuggingFaceModelCardSource>,
    pub speech_runtime: UnitSwitch,
    pub session_bus: BusLink<SessionBus>,
}

impl Default for VoiceDictationReadings {
    fn default() -> Self {
        Self {
            dictation: LatestSourceValue::default(),
            engine: LatestSourceValue::default(),
            model_card: LatestSourceValue::default(),
            speech_runtime: UnitSwitch::new(
                ScopedSystemdUnit {
                    scope: SystemdUnitScope::UserSession,
                    unit_name: DICTATION_UNIT.to_owned(),
                },
                SPEECH_RUNTIME,
                BusLink::Connecting,
            ),
            session_bus: BusLink::Connecting,
        }
    }
}

pub(super) fn loaded_engine_section(
    engine: &NotulistEngine,
    describe: impl FnOnce(&DictationEngine) -> SectionBody,
) -> SectionBody {
    match &engine.engine {
        EngineState::SpeechModelReady(loaded) => describe(loaded),
        EngineState::LoadingSpeechModel => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("the speech model is loading".into()),
        },
        EngineState::SpeechModelUnavailable(_) => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("the speech model is unavailable".into()),
        },
    }
}

impl VoiceDictationReadings {
    pub(super) fn loaded_engine(&self) -> Option<&DictationEngine> {
        match &self.engine.get()?.engine {
            EngineState::SpeechModelReady(engine) => Some(engine),
            EngineState::LoadingSpeechModel | EngineState::SpeechModelUnavailable(_) => None,
        }
    }

    pub(super) fn model_repository(&self) -> Option<String> {
        match ModelOrigin::from(self.loaded_engine()?) {
            ModelOrigin::HuggingFaceRepository(repository) => Some(repository),
            ModelOrigin::LocalFile => None,
        }
    }
}
