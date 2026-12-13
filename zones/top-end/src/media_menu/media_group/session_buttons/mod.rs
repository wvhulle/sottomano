use sottomano_panel_nodes::group_indicators::node_tree::{CardedNode, GroupState};
use sottomano_surfaces::hover_cards::hover_card_body::shown_hover_card::HoverCard;

use crate::media_menu::media_group::player_group::PlayerRowFromParent;
mod confirm_button;

use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::{ConfirmButton, ConfirmPolicy, ConfirmStage},
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    indicator_controls::IndicatorPinning,
    node_tree::{
        DrawPlacement, GestureResponse, IndicatorState, NodeAction, NodeGesture, NodeGestures,
        NodeStateMessage, PanelItem, PanelNode, Presence,
    },
};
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
    pub fn presence(media: &Media) -> Presence {
        if media.capabilities.stop == CommandOffer::Offered && media.status != Status::Stopped {
            Presence::Listed
        } else {
            Presence::Unlisted
        }
    }
}

impl PanelNode for StopButton {
    type Message = StopMessage;
    type FromParent<'parent> = PlayerRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, StopMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, StopMessage> {
            status_glyph(
                IconGlyph::from(Phosphor::Stop(Activity::Off.weight())),
                STOPPED_LOOK,
                config.theme.font.icon_size_px,
            )
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .glyph(icon_view(config))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .pressed_by(self.gestures(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self
                .gestures(config, from_parent)
                .panel_item(icon_view(config)),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, StopMessage> {
        let Some(media) = from_parent.media.get() else {
            return NodeGestures::default();
        };
        match Self::presence(media) {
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
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<StopMessage> {
        match message {
            StopMessage::Pressed => NodeAction::None,
            StopMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for StopButton {
    fn name(&self) -> NodeName {
        NodeName::fixed(STOP_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card(Vec::new())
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

    fn value_view<'node>(&self, config: &Config) -> Element<'node, QuitMessage> {
        configured_confirm_button(
            &self.quit_button,
            config,
            Phosphor::Power(Weight::Regular),
            QuitMessage::Quit,
            QuitMessage::CancelQuit,
        )
    }

    pub fn presence(media: &Media) -> Presence {
        match media.capabilities.quit {
            CommandOffer::Offered => Presence::Listed,
            CommandOffer::NotOffered => Presence::Unlisted,
        }
    }
}

impl PanelNode for QuitButton {
    type Message = QuitMessage;
    type FromParent<'parent> = PlayerRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, QuitMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .value(self.value_view(config))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, QuitMessage> {
        let Some(media) = from_parent.media.get() else {
            return NodeGestures::default();
        };
        match Self::presence(media) {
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
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<QuitMessage> {
        match message {
            QuitMessage::Quit => NodeAction::None,
            QuitMessage::CancelQuit => {
                self.quit_button.disarm();
                NodeAction::None
            }
            QuitMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for QuitButton {
    fn name(&self) -> NodeName {
        NodeName::fixed(QUIT_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card(Vec::new())
    }
}
