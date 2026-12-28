use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
    rc::Rc,
};

use corredo::{
    press_actions::{ConfirmButton, ConfirmPolicy, MouseGesture},
    value_controls::SeekMessage,
};
use sottomano_panel_nodes::group_indicators::{
    indicator_controls::IndicatorPinning,
    node_tree::{
        BusLink, GestureResponse, GroupState, IndicatorNode, KeyedChildEvent, NodeStateMessage,
        PressStates,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
    },
};
use sottomano_surfaces::{
    background_runtime::background_work::SourceDelivery,
    icon_catalog::icon_handle::IconHandle,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupInstance, IndicatorGroupKey},
    indicator_keys::player_indicators::PlayerIndicatorKey,
};
use sottomano_system_readings::{
    Source,
    media_playback_audio::{
        lrclib_synced_lyrics::{LyricsQuery, TrackLyricsSource},
        mpris_players::{Command, CommandOffer, MediaSource, mpris_player_name},
    },
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
};

pub use super::player_readings::{PlayerInput, PlayerReadings, SessionCoverArt};
use super::{
    lyrics::{TrackLyricLine, TrackLyricsLookup},
    seek_position::{SeekBar, SeekPosition, seek_offer},
    session_buttons::{QuitButton, StopButton},
    track::PlayingTrack,
    transport::{TransportControl, TransportKind},
};

pub struct PlayerGroup {
    pub bus: String,
    pub readings: PlayerReadings,
    pub indicators: BTreeMap<PlayerIndicatorKey, Box<dyn IndicatorNode<PlayerGroup>>>,
    pub press_states: PressStates<PlayerGroup, ()>,
    pub state: GroupState,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum PlayerIndicatorMessage {
    Raise,
    Seek(SeekMessage),
    Command(Command),
    Quit,
    CancelQuit,
}

#[derive(Debug, Clone)]
pub enum PlayerMessage {
    Lyrics(LyricsQuery, Box<SourceDelivery<TrackLyricsSource>>),
    CommandRefused(<MediaSource as Source>::SourceError),
    ArtLoaded { url: String, handle: IconHandle },
    RaiseByMpris,
    Seek(SeekMessage),
    Indicator(KeyedChildEvent<PlayerIndicatorKey, PlayerIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<PlayerIndicatorKey, PlayerIndicatorMessage>> for PlayerMessage {
    fn from(event: KeyedChildEvent<PlayerIndicatorKey, PlayerIndicatorMessage>) -> Self {
        PlayerMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for PlayerMessage {
    fn from(message: NodeStateMessage) -> Self {
        PlayerMessage::State(message)
    }
}

impl Index<PlayerIndicatorKey> for PlayerGroup {
    type Output = dyn IndicatorNode<PlayerGroup>;

    fn index(&self, key: PlayerIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for PlayerGroup {
    type ChildKey = PlayerIndicatorKey;
    type Child = dyn IndicatorNode<PlayerGroup>;
    type ChildMessage = PlayerIndicatorMessage;
    type ChildInput<'parent> = PlayerInput<'parent>;
    type Message = PlayerMessage;

    fn child_keys(&self) -> impl Iterator<Item = PlayerIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for PlayerGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(mpris_player_name(&self.bus))
    }
}

pub(super) fn player_identity(bus: &str, durable: String) -> IndicatorGroupKey {
    IndicatorGroupKey {
        family: IndicatorGroupFamily::Media,
        instance: IndicatorGroupInstance::Session {
            durable: durable.into(),
            session: bus.to_owned().into(),
        },
    }
}

fn unpinnable<Node: IndicatorNode<PlayerGroup> + 'static>(
    mut node: Node,
) -> Box<dyn IndicatorNode<PlayerGroup>> {
    node.state_mut().indicator_mut().pinning = IndicatorPinning::Unpinnable;
    Box::new(node)
}

impl PlayerGroup {
    pub(crate) fn listed_indicators()
    -> BTreeMap<PlayerIndicatorKey, Box<dyn IndicatorNode<PlayerGroup>>> {
        let transports = [
            TransportKind::Shuffle,
            TransportKind::Previous,
            TransportKind::PlayOrPause,
            TransportKind::Next,
            TransportKind::Loop,
        ]
        .map(
            |kind| -> (PlayerIndicatorKey, Box<dyn IndicatorNode<PlayerGroup>>) {
                (
                    PlayerIndicatorKey::from(kind),
                    Box::new(TransportControl::from(kind)),
                )
            },
        );
        let session_indicators: [(PlayerIndicatorKey, Box<dyn IndicatorNode<PlayerGroup>>); 5] = [
            (
                PlayerIndicatorKey::Track,
                unpinnable(PlayingTrack::default()),
            ),
            (
                PlayerIndicatorKey::Lyrics,
                Box::new(TrackLyricLine::default()),
            ),
            (
                PlayerIndicatorKey::Position,
                unpinnable(SeekPosition::default()),
            ),
            (PlayerIndicatorKey::Stop, Box::new(StopButton::default())),
            (PlayerIndicatorKey::Quit, unpinnable(QuitButton::default())),
        ];
        transports.into_iter().chain(session_indicators).collect()
    }

    #[must_use]
    pub fn new(
        bus: String,
        group_key: IndicatorGroupKey,
        session_bus: BusLink<SessionBus>,
        system_bus: BusLink<SystemBus>,
    ) -> Self {
        let state = GroupState::from(group_key);
        Self {
            session_bus,
            system_bus,
            bus,
            readings: PlayerReadings {
                lyrics: TrackLyricsLookup::Unqueried,
                cover_art: SessionCoverArt::NotLoaded,
                seek_bar: SeekBar::default(),
                quit_button: ConfirmButton::new(ConfirmPolicy::ConfirmFirst),
            },
            indicators: Self::listed_indicators(),
            press_states: PressStates {
                current: |_group, input| match seek_offer(input.media) {
                    CommandOffer::Offered => PressOffer::Offered(()),
                    CommandOffer::NotOffered => PressOffer::Unoffered,
                },
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::Scroll,
                        does: "seek in the track",
                        respond: |_group: &PlayerGroup, (), _input, _config| {
                            GestureResponse::Scrolls(Rc::new(|delta| {
                                PlayerMessage::Seek(SeekMessage::Scroll(delta))
                            }))
                        },
                    }],
                )]),
            },
            state,
        }
    }
}
