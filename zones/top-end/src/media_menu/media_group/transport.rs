use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::press_actions::{MouseGesture, PressAction};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, GestureResponse, IndicatorNode, NodeGestures, Presence, PressStates, SectionNode,
    panel_node::PanelNode,
    press_states::{PressNode, PressOffer},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_keys::player_indicators::PlayerIndicatorKey,
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_readings::media_playback_audio::mpris_players::{
    Command, CommandOffer, LoopMode, Media, PlayerSetting, QueueOrder, Status,
};
use sottomano_toml_config::Config;

use super::player_group::{PlayerGroup, PlayerIndicatorMessage, PlayerInput};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportKind {
    Shuffle,
    Previous,
    PlayOrPause,
    Next,
    Loop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportPress {
    ShuffleQueue,
    PlayInOrder,
    PreviousTrack,
    Play,
    Pause,
    NextTrack,
    LoopPlaylist,
    LoopTrack,
    StopLooping,
}

struct TransportFace {
    glyph: Phosphor,
    look: StatusLook,
}

impl From<TransportKind> for PlayerIndicatorKey {
    fn from(kind: TransportKind) -> Self {
        match kind {
            TransportKind::Shuffle => PlayerIndicatorKey::Shuffle,
            TransportKind::Previous => PlayerIndicatorKey::PreviousTrack,
            TransportKind::PlayOrPause => PlayerIndicatorKey::PlayOrPause,
            TransportKind::Next => PlayerIndicatorKey::NextTrack,
            TransportKind::Loop => PlayerIndicatorKey::Loop,
        }
    }
}

impl TransportKind {
    fn presses(self) -> &'static [TransportPress] {
        match self {
            TransportKind::Shuffle => &[TransportPress::ShuffleQueue, TransportPress::PlayInOrder],
            TransportKind::Previous => &[TransportPress::PreviousTrack],
            TransportKind::PlayOrPause => &[TransportPress::Play, TransportPress::Pause],
            TransportKind::Next => &[TransportPress::NextTrack],
            TransportKind::Loop => &[
                TransportPress::LoopPlaylist,
                TransportPress::LoopTrack,
                TransportPress::StopLooping,
            ],
        }
    }

    const fn resting_press(self) -> TransportPress {
        match self {
            TransportKind::Shuffle => TransportPress::ShuffleQueue,
            TransportKind::Previous => TransportPress::PreviousTrack,
            TransportKind::PlayOrPause => TransportPress::Play,
            TransportKind::Next => TransportPress::NextTrack,
            TransportKind::Loop => TransportPress::LoopPlaylist,
        }
    }

    fn offered_press(self, media: &Media) -> PressOffer<TransportPress> {
        let offered = |offer, press| match offer {
            CommandOffer::Offered => PressOffer::Offered(press),
            CommandOffer::NotOffered => PressOffer::Unoffered,
        };
        match self {
            TransportKind::Shuffle => match media.queue_order {
                PlayerSetting::Controllable(QueueOrder::InOrder) => {
                    PressOffer::Offered(TransportPress::ShuffleQueue)
                }
                PlayerSetting::Controllable(QueueOrder::Shuffled) => {
                    PressOffer::Offered(TransportPress::PlayInOrder)
                }
                PlayerSetting::Uncontrollable => PressOffer::Unoffered,
            },
            TransportKind::Previous => offered(
                media.capabilities.go_previous,
                TransportPress::PreviousTrack,
            ),
            TransportKind::PlayOrPause => match media.status {
                Status::Playing => offered(media.capabilities.pause, TransportPress::Pause),
                Status::Paused | Status::Stopped => {
                    offered(media.capabilities.play, TransportPress::Play)
                }
            },
            TransportKind::Next => offered(media.capabilities.go_next, TransportPress::NextTrack),
            TransportKind::Loop => match media.loop_mode {
                PlayerSetting::Controllable(LoopMode::Off) => {
                    PressOffer::Offered(TransportPress::LoopPlaylist)
                }
                PlayerSetting::Controllable(LoopMode::Playlist) => {
                    PressOffer::Offered(TransportPress::LoopTrack)
                }
                PlayerSetting::Controllable(LoopMode::Track) => {
                    PressOffer::Offered(TransportPress::StopLooping)
                }
                PlayerSetting::Uncontrollable => PressOffer::Unoffered,
            },
        }
    }
}

impl TransportPress {
    const fn does(self) -> &'static str {
        match self {
            TransportPress::ShuffleQueue => "shuffle the queue",
            TransportPress::PlayInOrder => "play in order",
            TransportPress::PreviousTrack => "go to the previous track",
            TransportPress::Play => "play",
            TransportPress::Pause => "pause",
            TransportPress::NextTrack => "skip to the next track",
            TransportPress::LoopPlaylist => "loop the playlist",
            TransportPress::LoopTrack => "loop this track",
            TransportPress::StopLooping => "stop looping",
        }
    }

    const fn command(self) -> Command {
        match self {
            TransportPress::ShuffleQueue => Command::SetQueueOrder(QueueOrder::Shuffled),
            TransportPress::PlayInOrder => Command::SetQueueOrder(QueueOrder::InOrder),
            TransportPress::PreviousTrack => Command::Previous,
            TransportPress::Play => Command::Play,
            TransportPress::Pause => Command::Pause,
            TransportPress::NextTrack => Command::Next,
            TransportPress::LoopPlaylist => Command::SetLoopMode(LoopMode::Playlist),
            TransportPress::LoopTrack => Command::SetLoopMode(LoopMode::Track),
            TransportPress::StopLooping => Command::SetLoopMode(LoopMode::Off),
        }
    }

    fn face(self) -> TransportFace {
        let plain = |glyph| TransportFace {
            glyph,
            look: StatusLook::default(),
        };
        let queue = |queue_order| {
            let look = StatusLook::from(queue_order);
            TransportFace {
                glyph: Phosphor::Shuffle(look.activity.weight()),
                look,
            }
        };
        let repeat = |loop_mode| {
            let look = StatusLook::from(loop_mode);
            TransportFace {
                glyph: Phosphor::Repeat(look.activity.weight()),
                look,
            }
        };
        match self {
            TransportPress::ShuffleQueue => queue(QueueOrder::InOrder),
            TransportPress::PlayInOrder => queue(QueueOrder::Shuffled),
            TransportPress::PreviousTrack => plain(Phosphor::SkipBack(Weight::Fill)),
            TransportPress::Play => plain(Phosphor::PlayCircle(Weight::Fill)),
            TransportPress::Pause => plain(Phosphor::PauseCircle(Weight::Fill)),
            TransportPress::NextTrack => plain(Phosphor::SkipForward(Weight::Fill)),
            TransportPress::LoopPlaylist => repeat(LoopMode::Off),
            TransportPress::LoopTrack => repeat(LoopMode::Playlist),
            TransportPress::StopLooping => {
                let look = StatusLook::from(LoopMode::Track);
                TransportFace {
                    glyph: Phosphor::RepeatOnce(look.activity.weight()),
                    look,
                }
            }
        }
    }
}

pub struct TransportControl {
    pub state: ChildState,
    pub kind: TransportKind,
    pub sections: BTreeMap<TransportSection, SectionNode<TransportControl>>,
    pub press_states: PressStates<TransportControl, TransportPress>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportSection {}

impl From<TransportKind> for TransportControl {
    fn from(kind: TransportKind) -> Self {
        Self {
            state: ChildState::default(),
            kind,
            sections: BTreeMap::new(),
            press_states: PressStates {
                current: |node, input| node.offered_press(input),
                presses: kind
                    .presses()
                    .iter()
                    .map(|press| {
                        let transport_press = PressNode {
                            gesture: MouseGesture::LeftClick,
                            does: press.does(),
                            respond: |_node: &TransportControl,
                                      press: TransportPress,
                                      _input,
                                      _config| {
                                GestureResponse::Sends(PlayerIndicatorMessage::Command(
                                    press.command(),
                                ))
                            },
                        };
                        (*press, vec![transport_press])
                    })
                    .collect(),
            },
        }
    }
}

impl TransportControl {
    fn offered_press(&self, input: PlayerInput<'_>) -> PressOffer<TransportPress> {
        match input.media.get() {
            Some(media) => self.kind.offered_press(media),
            None => PressOffer::Unoffered,
        }
    }
}

impl Display for TransportControl {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        PlayerIndicatorKey::from(self.kind).fmt(formatter)
    }
}

impl Index<TransportSection> for TransportControl {
    type Output = SectionNode<TransportControl>;

    fn index(&self, section: TransportSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for TransportControl {
    type ChildKey = TransportSection;
    type Child = SectionNode<TransportControl>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = PlayerInput<'parent>;
    type Message = PlayerIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = TransportSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<PlayerGroup> for TransportControl {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: PlayerInput<'_>, _clock: Clock) -> Presence {
        match self.offered_press(input) {
            PressOffer::Offered(_) => Presence::Listed,
            PressOffer::Unoffered => Presence::Unlisted,
        }
    }
    fn node_glyph(&self) -> IconGlyph {
        self.kind.resting_press().face().glyph.into()
    }

    fn icon<'node>(
        &'node self,
        input: PlayerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, PlayerIndicatorMessage> {
        match self.offered_press(input) {
            PressOffer::Offered(press) => {
                let face = press.face();
                status_glyph(
                    IconGlyph::from(face.glyph),
                    face.look,
                    config.theme.font.icon_size_px,
                )
            }
            PressOffer::Unoffered => Space::new().into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        input: PlayerInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, PlayerIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
