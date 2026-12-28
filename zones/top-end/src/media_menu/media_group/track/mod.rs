mod track_hover_card;

use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use iced::{
    Element, Task,
    widget::{rich_text, span, text::Span},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, GestureResponse, IndicatorNode, NodeGestures, NodeValue, PressStates, SectionNode,
    panel_node::PanelNode,
    press_states::{PressNode, PressOffer},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    icon_catalog::icon_handle::IconHandle,
    indicator_keys::player_indicators::PlayerIndicatorKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::resolved_font_faces,
    },
};
use sottomano_system_readings::{
    Source,
    media_playback_audio::{
        mpris_players,
        mpris_players::{CommandOffer, CoverArtUrl, Media, MediaSource, Status, TrackTitle},
    },
    system_protocol_clients::dbus_desktop_buses::OwnerProcess,
};
use sottomano_toml_config::Config;

use self::track_hover_card::{track_search_section, track_section};
use super::player_group::{
    PlayerGroup, PlayerIndicatorMessage, PlayerInput, PlayerMessage, SessionCoverArt,
};

pub(super) fn playback_state(media: &Media) -> StatusLook {
    if media.status == Status::Playing {
        StatusLook::default()
    } else {
        StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        }
    }
}

fn label_spans<'view>(config: &Config, media: &Media) -> Vec<Span<'view>> {
    let title = match &media.title {
        TrackTitle::Titled(title) => title,
        TrackTitle::Untitled => &media.identity,
    };
    vec![span(title.clone()).font(resolved_font_faces(&config.theme.font).regular)]
}

pub(super) fn player_section(player_snapshot: &LatestSourceValue<MediaSource>) -> Section {
    player_snapshot.section(|media| {
        SectionBody::from(dictionary_table([
            LabeledValue::new("Player", media.identity.clone()),
            LabeledValue::new("State", media.status.label()),
        ]))
    })
}

pub(super) fn cover_art_load(
    media: &Media,
    cover_art: &SessionCoverArt,
) -> Option<Task<PlayerMessage>> {
    let CoverArtUrl::Advertised(url) = media.art_url.clone() else {
        return None;
    };
    if let SessionCoverArt::Loaded(_) = cover_art {
        return None;
    }
    let loading = {
        let url = url.clone();
        async move { mpris_players::load_art(&url).await }
    };
    Some(Task::future(loading).and_then(move |pixels| {
        Task::done(PlayerMessage::ArtLoaded {
            url: url.clone(),
            handle: IconHandle::from(&pixels),
        })
    }))
}

pub struct PlayingTrack {
    pub state: ChildState,
    pub sections: BTreeMap<PlayingTrackSection, SectionNode<PlayingTrack>>,
    pub press_states: PressStates<PlayingTrack, ()>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlayingTrackSection {
    Track,
    Search,
}

impl Default for PlayingTrack {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    PlayingTrackSection::Track,
                    SectionNode::<PlayingTrack>::listed(
                        MediaSource::NAME,
                        |_node, input, _config, clock| {
                            input.readings.media.section(|media| {
                                track_section(media, input.desktop_entries, clock.instant)
                            })
                        },
                    ),
                ),
                (
                    PlayingTrackSection::Search,
                    SectionNode::<PlayingTrack>::listed(
                        "Search",
                        |_node, input, _config, _clock| {
                            input.readings.media.titled_section("Search", |media| {
                                track_search_section(media, input.desktop_entries)
                            })
                        },
                    ),
                ),
            ]),
            press_states: PressStates {
                current: |_node, input| match input.readings.media.get() {
                    Some(media)
                        if media.owner != OwnerProcess::Unidentified
                            || media.capabilities.raise == CommandOffer::Offered =>
                    {
                        PressOffer::Offered(())
                    }
                    Some(_) | None => PressOffer::Unoffered,
                },
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::LeftClick,
                        does: "bring the player's window forward",
                        respond: |_node, (), _input, _config| {
                            GestureResponse::Sends(PlayerIndicatorMessage::Raise)
                        },
                    }],
                )]),
            },
        }
    }
}

impl Display for PlayingTrack {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        PlayerIndicatorKey::Track.fmt(formatter)
    }
}

impl Index<PlayingTrackSection> for PlayingTrack {
    type Output = SectionNode<PlayingTrack>;

    fn index(&self, section: PlayingTrackSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for PlayingTrack {
    type ChildKey = PlayingTrackSection;
    type Child = SectionNode<PlayingTrack>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = PlayerInput<'parent>;
    type Message = PlayerIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = PlayingTrackSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<PlayerGroup> for PlayingTrack {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        input: PlayerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, PlayerIndicatorMessage> {
        let size = config.theme.font.icon_size_px;
        let look = match input.readings.media.get() {
            Some(media) => playback_state(media),
            None => StatusLook::default(),
        };
        match &input.readings.cover_art {
            SessionCoverArt::Loaded(art) => art.handle.view(size),
            SessionCoverArt::NotLoaded => status_glyph(
                IconGlyph::from(Phosphor::VinylRecord(Weight::Regular)),
                look,
                size,
            ),
        }
    }
    fn value<'node>(
        &'node self,
        input: PlayerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, PlayerIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&input.readings.media).view(
            config,
            |media| {
                rich_text(label_spans(config, media))
                    .style(StatusLook::default().text_style())
                    .size(config.theme.font.text_size_px)
                    .into()
            },
        ))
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
