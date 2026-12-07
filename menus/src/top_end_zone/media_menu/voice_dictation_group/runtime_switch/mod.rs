use sottomano_surfaces::hover_cards::hover_card_body::{
    Section, hover_card_source_delivery::HoverCard,
};

use crate::group_indicators::node_tree::{CardedNode, GroupState};
pub(super) mod speech_runtime_sections;

use std::borrow::Cow;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription};
use notulist_client::EngineState;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::MouseGesture,
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::voice_dictation_input::notulist_dbus_dictation::NotulistDictation;
use sottomano_toml_config::Config;

use self::speech_runtime_sections::{
    idle_runtime_glyph, speech_runtime_glyph, speech_runtime_sections,
};
use super::VoiceReadings;
use crate::group_indicators::{
    node_tree::{
        DrawPlacement, GestureResponse, IndicatorState, Liveness, NodeAction, NodeGesture,
        NodeGestures, NodeStateMessage, PanelItem, PanelNode, Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
    toggle_control::SwitchPosition,
    unit_switch::{ServiceReadiness, UnitSwitch, UnitSwitchMessage},
};

pub(super) const SPEECH_RUNTIME_NAME: &str = "Speech runtime";

pub struct SpeechRuntime {
    pub runtime: UnitSwitch,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum SpeechRuntimeMessage {
    Unit(UnitSwitchMessage),
    Pressed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for SpeechRuntimeMessage {
    fn from(message: NodeStateMessage) -> Self {
        SpeechRuntimeMessage::State(message)
    }
}

fn readiness(dictation: &SubscribedSnapshot<NotulistDictation>) -> ServiceReadiness {
    match dictation.get() {
        Some(_) => ServiceReadiness::Serving,
        None => ServiceReadiness::NotYetServing,
    }
}

impl SpeechRuntime {
    #[must_use]
    pub fn presence(&self) -> Presence {
        match self.runtime.activity() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        input: &'_ VoiceReadings,
    ) -> Element<'node, SpeechRuntimeMessage> {
        let glyph = input
            .loaded_engine()
            .map_or_else(idle_runtime_glyph, speech_runtime_glyph);
        let look = match self.runtime.switch_indicator(readiness(&input.dictation)) {
            Some(indicator) => indicator.shown_status_look(),
            None => StatusLook::default(),
        };
        status_glyph(glyph, look, config.theme.font.icon_size_px)
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        input: &'node VoiceReadings,
    ) -> Element<'node, SpeechRuntimeMessage> {
        self.gestures(config, input).power_glyph().view(config)
    }
}

impl PanelNode for SpeechRuntime {
    type Message = SpeechRuntimeMessage;
    type FromParent<'parent> = &'parent VoiceReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, SpeechRuntimeMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config, from_parent))
                        .value(self.value_view(config, from_parent))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, from_parent))
                .value(self.value_view(config, from_parent))
                .pressed_by(self.gestures(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, from_parent),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, SpeechRuntimeMessage> {
        let Some(activity) = self.runtime.activity() else {
            return NodeGestures::default();
        };
        let position = SwitchPosition::from(activity);
        let presses = self.runtime.face.presses;
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed(match position {
                    SwitchPosition::On => presses.turning_off,
                    SwitchPosition::Off => presses.turning_on,
                }),
                response: GestureResponse::Switches {
                    position,
                    message: SpeechRuntimeMessage::Pressed,
                },
            }],
        }
    }

    fn update(
        &mut self,
        message: SpeechRuntimeMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<SpeechRuntimeMessage> {
        match message {
            SpeechRuntimeMessage::Unit(unit_message) => self
                .runtime
                .update(unit_message, clock)
                .map(SpeechRuntimeMessage::Unit)
                .into(),
            SpeechRuntimeMessage::Pressed => {
                self.runtime.press().map(SpeechRuntimeMessage::Unit).into()
            }
            SpeechRuntimeMessage::State(message) => {
                self.runtime.adopt_buses(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<SpeechRuntimeMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => {
                self.runtime.subscription().map(SpeechRuntimeMessage::Unit)
            }
        }
    }
}

impl CardedNode for SpeechRuntime {
    fn name(&self) -> NodeName {
        NodeName::fixed(SPEECH_RUNTIME_NAME)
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
            let runtime_sections =
                readings
                    .engine
                    .sections_described_by(|sample| match &sample.engine {
                        EngineState::SpeechModelReady(engine) => speech_runtime_sections(engine),
                        EngineState::LoadingSpeechModel
                        | EngineState::SpeechModelUnavailable(_) => Vec::new(),
                    });
            self.runtime
                .hover_card(readiness(&readings.dictation))
                .into_iter()
                .chain(runtime_sections)
                .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
