mod speech_runtime_section;

use std::{
    borrow::Cow,
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildState, IndicatorNode, NodeGestures, Presence, PressStates, SectionNode,
        panel_node::PanelNode, press_states::PressOffer,
    },
    toggle_control::SwitchPresses,
    unit_switch::{ServiceReadiness, UnitSwitchFace, unit_switch_response},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_keys::voice_dictation_indicators::VoiceDictationIndicatorKey,
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    systemd_units_journal::unit_active_state::{UnitActiveStateSource, UnitActivity},
    voice_dictation_input::{
        notulist_dbus_dictation::NotulistDictationSource,
        notulist_dbus_engine::NotulistEngineSource,
    },
};
use sottomano_toml_config::Config;

use self::speech_runtime_section::{speech_runtime_brand, speech_runtime_section};
use super::{
    VoiceDictationGroup, VoiceDictationReadings, VoiceIndicatorMessage, loaded_engine_section,
};

pub(super) const SPEECH_RUNTIME: UnitSwitchFace = UnitSwitchFace {
    name: Cow::Borrowed("Speech runtime"),
    presses: SwitchPresses {
        turning_on: "load the speech model and the input method so dictation can start",
        turning_off: "stop dictation, unload the speech model and free the GPU",
    },
};

fn readiness(dictation: &LatestSourceValue<NotulistDictationSource>) -> ServiceReadiness {
    match dictation.get() {
        Some(_) => ServiceReadiness::Serving,
        None => ServiceReadiness::NotYetServing,
    }
}

pub struct SpeechRuntime {
    pub state: ChildState,
    pub sections: BTreeMap<SpeechRuntimeSection, SectionNode<SpeechRuntime>>,
    pub press_states: PressStates<SpeechRuntime, UnitActivity>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeechRuntimeSection {
    Service,
    Engine,
}

impl Default for SpeechRuntime {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            press_states: PressStates::<SpeechRuntime, UnitActivity>::unit_switched(
                |_node, input| match input.speech_runtime.activity() {
                    Some(activity) => PressOffer::Offered(activity),
                    None => PressOffer::Unoffered,
                },
                SPEECH_RUNTIME.presses,
                |_node, activity, _input, _config| {
                    unit_switch_response(activity, VoiceIndicatorMessage::SpeechRuntimePressed)
                },
            ),
            sections: BTreeMap::from([
                (
                    SpeechRuntimeSection::Service,
                    SectionNode::<SpeechRuntime>::listed(
                        UnitActiveStateSource::NAME,
                        |_node, input, _config, _clock| {
                            input.speech_runtime.section(readiness(&input.dictation))
                        },
                    ),
                ),
                (
                    SpeechRuntimeSection::Engine,
                    SectionNode::<SpeechRuntime>::listed(
                        NotulistEngineSource::NAME,
                        |_node, input, _config, _clock| {
                            input.engine.section(|engine| {
                                loaded_engine_section(engine, speech_runtime_section)
                            })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for SpeechRuntime {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        VoiceDictationIndicatorKey::SpeechRuntime.fmt(formatter)
    }
}

impl Index<SpeechRuntimeSection> for SpeechRuntime {
    type Output = SectionNode<SpeechRuntime>;

    fn index(&self, section: SpeechRuntimeSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for SpeechRuntime {
    type ChildKey = SpeechRuntimeSection;
    type Child = SectionNode<SpeechRuntime>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent VoiceDictationReadings;
    type Message = VoiceIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = SpeechRuntimeSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<VoiceDictationGroup> for SpeechRuntime {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &VoiceDictationReadings, _clock: Clock) -> Presence {
        match input.speech_runtime.activity() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }
    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Engine(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: &'node VoiceDictationReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, VoiceIndicatorMessage> {
        let glyph = input
            .loaded_engine()
            .and_then(speech_runtime_brand)
            .map_or_else(|| self.node_glyph(), IconGlyph::from);
        let look = match input
            .speech_runtime
            .switch_indicator(readiness(&input.dictation))
        {
            Some(indicator) => indicator.shown_status_look(),
            None => StatusLook::default(),
        };
        status_glyph(glyph, look, config.theme.font.icon_size_px)
    }
    fn value<'node>(
        &'node self,
        input: &'node VoiceDictationReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, VoiceIndicatorMessage> {
        ControlledValue::Uncontrolled(
            self.press_states
                .offered(self, input, config)
                .power_glyph()
                .view(config),
        )
    }

    fn gestures<'node>(
        &'node self,
        input: &'node VoiceDictationReadings,
        config: &'node Config,
    ) -> NodeGestures<'node, VoiceIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
