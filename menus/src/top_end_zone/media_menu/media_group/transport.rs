use std::borrow::Cow;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{MouseGesture, hover_card_body::hover_card_source_delivery::HoverCard},
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::media_playback_audio::mpris_players::{
    Command, CommandOffer, LoopMode, Media, PlayerSetting, QueueOrder, Status,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode, Presence,
    },
    top_end_zone::media_menu::media_group::player_group::PlayerReadings,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportKind {
    Shuffle,
    Previous,
    PlayOrPause,
    Next,
    Loop,
}

impl TransportKind {
    pub const ALL: [Self; 5] = [
        Self::Shuffle,
        Self::Previous,
        Self::PlayOrPause,
        Self::Next,
        Self::Loop,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Shuffle => "Shuffle",
            Self::Previous => "Previous track",
            Self::PlayOrPause => "Play or pause",
            Self::Next => "Next track",
            Self::Loop => "Loop",
        }
    }
}

struct TransportButton {
    glyph: Phosphor,
    look: StatusLook,
    does: &'static str,
    command: Command,
}

fn shuffle_button(media: &Media) -> Option<TransportButton> {
    let PlayerSetting::Controllable(queue_order) = media.queue_order else {
        return None;
    };
    let look = StatusLook::from(queue_order);
    Some(TransportButton {
        glyph: Phosphor::Shuffle(look.activity.weight()),
        look,
        does: match queue_order {
            QueueOrder::Shuffled => "play in order",
            QueueOrder::InOrder => "shuffle the queue",
        },
        command: Command::SetQueueOrder(queue_order.flipped()),
    })
}

fn offered_button(
    offer: CommandOffer,
    glyph: Phosphor,
    does: &'static str,
    command: Command,
) -> Option<TransportButton> {
    (offer == CommandOffer::Offered).then_some(TransportButton {
        glyph,
        look: StatusLook::default(),
        does,
        command,
    })
}

fn play_or_pause_button(media: &Media) -> Option<TransportButton> {
    match media.status {
        Status::Playing => offered_button(
            media.capabilities.pause,
            Phosphor::PauseCircle(Weight::Fill),
            "pause",
            Command::Pause,
        ),
        Status::Paused | Status::Stopped => offered_button(
            media.capabilities.play,
            Phosphor::PlayCircle(Weight::Fill),
            "play",
            Command::Play,
        ),
    }
}

fn loop_button(media: &Media) -> Option<TransportButton> {
    let PlayerSetting::Controllable(mode) = media.loop_mode else {
        return None;
    };
    let look = StatusLook::from(mode);
    Some(TransportButton {
        glyph: match mode {
            LoopMode::Off | LoopMode::Playlist => Phosphor::Repeat(look.activity.weight()),
            LoopMode::Track => Phosphor::RepeatOnce(look.activity.weight()),
        },
        look,
        does: match mode.cycled() {
            LoopMode::Off => "stop looping",
            LoopMode::Playlist => "loop the playlist",
            LoopMode::Track => "loop this track",
        },
        command: Command::SetLoopMode(mode.cycled()),
    })
}

fn transport_button(kind: TransportKind, media: &Media) -> Option<TransportButton> {
    match kind {
        TransportKind::Shuffle => shuffle_button(media),
        TransportKind::Previous => offered_button(
            media.capabilities.go_previous,
            Phosphor::SkipBack(Weight::Fill),
            "go to the previous track",
            Command::Previous,
        ),
        TransportKind::PlayOrPause => play_or_pause_button(media),
        TransportKind::Next => offered_button(
            media.capabilities.go_next,
            Phosphor::SkipForward(Weight::Fill),
            "skip to the next track",
            Command::Next,
        ),
        TransportKind::Loop => loop_button(media),
    }
}

pub struct TransportControl {
    pub kind: TransportKind,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum TransportMessage {
    Pressed(Command),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for TransportMessage {
    fn from(message: NodeStateMessage) -> Self {
        TransportMessage::State(message)
    }
}

impl TransportControl {
    pub fn presence(&self, media: &Media) -> Presence {
        match transport_button(self.kind, media) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        input: &'_ PlayerReadings,
    ) -> Element<'node, TransportMessage> {
        let Some(button) = input
            .media
            .get()
            .and_then(|media| transport_button(self.kind, media))
        else {
            return Space::new().into();
        };
        status_glyph(
            IconGlyph::from(button.glyph),
            button.look,
            config.theme.font.icon_size_px,
        )
    }
}

impl PanelNode for TransportControl {
    type Message = TransportMessage;
    type FromParent<'parent> = &'parent PlayerReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, TransportMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .glyph(self.icon_view(config, from_parent))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, from_parent))
                .pressed_by(self.gestures(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self
                .gestures(config, from_parent)
                .panel_item(self.icon_view(config, from_parent)),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, TransportMessage> {
        let Some(button) = from_parent
            .media
            .get()
            .and_then(|media| transport_button(self.kind, media))
        else {
            return NodeGestures::default();
        };
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed(button.does),
                response: GestureResponse::Sends(TransportMessage::Pressed(button.command)),
            }],
        }
    }

    fn update(
        &mut self,
        message: TransportMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<TransportMessage> {
        match message {
            TransportMessage::Pressed(_) => NodeAction::None,
            TransportMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for TransportControl {
    fn name(&self) -> NodeName {
        NodeName::fixed(self.kind.name())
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
