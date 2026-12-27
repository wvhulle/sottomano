use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::Liveness;
use sottomano_surfaces::{
    background_runtime::background_work::source_subscription,
    indicator_keys::voice_dictation_indicators::VoiceDictationIndicatorKey,
};
use sottomano_system_readings::voice_dictation_input::{
    huggingface_model_card::HuggingFaceModelCardSource,
    notulist_dbus_dictation::NotulistDictationSource, notulist_dbus_engine::NotulistEngineSource,
};
use sottomano_toml_config::Config;

use super::{VoiceDictationGroup, VoiceDictationMessage};

impl VoiceDictationGroup {
    fn engine_feed(&self) -> Subscription<VoiceDictationMessage> {
        let engine_readers = [
            VoiceDictationIndicatorKey::SpeechRuntime,
            VoiceDictationIndicatorKey::SpeechModel,
            VoiceDictationIndicatorKey::RuntimeConfiguration,
            VoiceDictationIndicatorKey::InferenceHardware,
        ];
        match self.indicators.liveness_among(engine_readers, &self.state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .readings
                .session_bus
                .subscription(|session_bus| {
                    source_subscription(NotulistEngineSource { session_bus })
                })
                .map(|delivery| VoiceDictationMessage::Engine(Box::new(delivery))),
        }
    }

    fn model_card_feed(&self) -> Subscription<VoiceDictationMessage> {
        match self.indicators[VoiceDictationIndicatorKey::SpeechModel]
            .state
            .liveness(&self.state)
        {
            Liveness::Open => match self.readings.model_repository() {
                Some(repository) => source_subscription(HuggingFaceModelCardSource { repository })
                    .map(VoiceDictationMessage::ModelCard),
                None => Subscription::none(),
            },
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }

    fn runtime_feed(&self) -> Subscription<VoiceDictationMessage> {
        match self.indicators[VoiceDictationIndicatorKey::SpeechRuntime]
            .state
            .liveness(&self.state)
        {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .readings
                .speech_runtime
                .subscription()
                .map(VoiceDictationMessage::SpeechRuntime),
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<VoiceDictationMessage> {
        Subscription::batch([
            self.readings
                .session_bus
                .subscription(|session_bus| {
                    source_subscription(NotulistDictationSource { session_bus })
                })
                .map(VoiceDictationMessage::Dictation),
            self.engine_feed(),
            self.model_card_feed(),
            self.runtime_feed(),
            self.indicators
                .subscription(&self.readings, &self.state, config),
        ])
    }
}
