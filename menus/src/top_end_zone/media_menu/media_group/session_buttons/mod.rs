mod confirm_button;

use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::{ConfirmButton, ConfirmPolicy, ConfirmStage},
};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::MouseGesture,
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::media_playback_audio::mpris_players::{CommandOffer, Media, Status};
use sottomano_toml_config::{Config, severity::Severity};

use self::confirm_button::configured_confirm_button;
use super::player_group::PlayerRowInput;
use crate::group_indicators::{
    indicator_controls::IndicatorPinning,
    node_tree::{
        GestureResponse, IndicatorState, NodeAction, NodeGesture, NodeGestures, NodePlace,
        NodeStateMessage, PanelItem, PanelNode, Presence,
    },
};

pub const STOP_NAME: &str = "Stop";
pub const QUIT_NAME: &str = "Quit";

const STOPPED_LOOK: StatusLook = StatusLook {
    activity: Activity::Off,
    severity: Severity::Normal,
};

pub struct StopButton {
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum StopMessage {
    Pressed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for StopMessage {
    fn from(message: NodeStateMessage) -> Self {
        StopMessage::State(message)
    }
}

impl StopButton {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(STOP_NAME)
    }

    pub fn presence(&self, media: &Media) -> Presence {
        if media.capabilities.stop == CommandOffer::Offered && media.status != Status::Stopped {
            Presence::Listed
        } else {
            Presence::Unlisted
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, StopMessage> {
        status_glyph(
            IconGlyph::from(Phosphor::Stop(Activity::Off.weight())),
            STOPPED_LOOK,
            config.theme.font.icon_size_px,
        )
    }
}

impl PanelNode for StopButton {
    type Message = StopMessage;
    type Input<'input> = PlayerRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlayerRowInput<'node>,
    ) -> Element<'node, StopMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => self
                .gestures(config, input)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .glyph(self.icon_view(config))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config))
                .pressed_by(self.gestures(config, input))
                .view(&self.state, config),
            NodePlace::Handle(_) => self
                .gestures(config, input)
                .panel_item(self.icon_view(config)),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        input: PlayerRowInput<'node>,
    ) -> NodeGestures<'node, StopMessage> {
        let Some(media) = input.readings.media.get() else {
            return NodeGestures::default();
        };
        match self.presence(media) {
            Presence::Listed => NodeGestures {
                gestures: vec![NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: Cow::Borrowed("stop playback"),
                    response: GestureResponse::Sends(StopMessage::Pressed),
                }],
            },
            Presence::Unlisted => NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        message: StopMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<StopMessage> {
        match message {
            StopMessage::Pressed => NodeAction::None,
            StopMessage::State(message) => self.state.update(message).into(),
        }
    }
}

pub struct QuitButton {
    pub quit_button: ConfirmButton,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum QuitMessage {
    Quit,
    CancelQuit,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for QuitMessage {
    fn from(message: NodeStateMessage) -> Self {
        QuitMessage::State(message)
    }
}

impl QuitButton {
    pub fn new(state: IndicatorState) -> Self {
        Self {
            quit_button: ConfirmButton::new(ConfirmPolicy::ConfirmFirst),
            state: IndicatorState {
                pinning: IndicatorPinning::Unpinnable,
                ..state
            },
        }
    }

    pub fn name(&self) -> NodeName {
        NodeName::fixed(QUIT_NAME)
    }

    pub fn presence(&self, media: &Media) -> Presence {
        match media.capabilities.quit {
            CommandOffer::Offered => Presence::Listed,
            CommandOffer::NotOffered => Presence::Unlisted,
        }
    }

    fn value_view<'node>(&self, config: &Config) -> Element<'node, QuitMessage> {
        configured_confirm_button(
            &self.quit_button,
            config,
            Phosphor::Power(Weight::Regular),
            QuitMessage::Quit,
            QuitMessage::CancelQuit,
        )
    }
}

impl PanelNode for QuitButton {
    type Message = QuitMessage;
    type Input<'input> = PlayerRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlayerRowInput<'node>,
    ) -> Element<'node, QuitMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => self
                .gestures(config, input)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .value(self.value_view(config))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem | NodePlace::Handle(_) => self.value_view(config),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        input: PlayerRowInput<'node>,
    ) -> NodeGestures<'node, QuitMessage> {
        let Some(media) = input.readings.media.get() else {
            return NodeGestures::default();
        };
        match self.presence(media) {
            Presence::Listed => NodeGestures {
                gestures: vec![NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: Cow::Borrowed(match self.quit_button.stage {
                        ConfirmStage::Armed => "confirm quitting the player",
                        ConfirmStage::Idle => "quit the player",
                    }),
                    response: GestureResponse::Sends(QuitMessage::Quit),
                }],
            },
            Presence::Unlisted => NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        message: QuitMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<QuitMessage> {
        match message {
            QuitMessage::Quit => NodeAction::None,
            QuitMessage::CancelQuit => {
                self.quit_button.disarm();
                NodeAction::None
            }
            QuitMessage::State(message) => self.state.update(message).into(),
        }
    }
}
