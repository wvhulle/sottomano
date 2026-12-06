pub(super) mod speech_runtime_sections;

use notulist_client::EngineState;
use sottomano_surfaces::hover_cards::hover_card_body::Section;

use self::speech_runtime_sections::speech_runtime_sections;
use super::VoiceDictationGroup;
use crate::group_indicators::unit_switch::ServiceReadiness;

impl VoiceDictationGroup {
    pub(super) fn runtime_hover_card(&self) -> Vec<Section> {
        let runtime_sections = self
            .engine
            .sections_described_by(|sample| match &sample.engine {
                EngineState::SpeechModelReady(engine) => speech_runtime_sections(engine),
                EngineState::LoadingSpeechModel | EngineState::SpeechModelUnavailable(_) => {
                    Vec::new()
                }
            });
        let mut sections = self.runtime.hover_card(
            self.dictation
                .get()
                .map_or(ServiceReadiness::NotYetServing, |_| {
                    ServiceReadiness::Serving
                }),
        );
        sections.extend(runtime_sections);
        sections
    }
}
