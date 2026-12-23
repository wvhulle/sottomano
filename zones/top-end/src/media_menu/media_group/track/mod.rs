use sottomano_panel_nodes::group_indicators::node_tree::{CardedNode, GroupState, NodeValue};
use sottomano_surfaces::hover_cards::hover_card_body::{SectionBody, shown_hover_card::HoverCard};
use sottomano_system_readings::media_playback_audio::mpris_players::MediaSource;
pub(super) mod track_hover_card;

use std::borrow::Cow;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{
    Element, Task,
    widget::{rich_text, span, text::Span},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, GestureResponse, IndicatorState, NodeAction, NodeGesture, NodeGestures,
    NodeStateMessage, PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    icon_catalog::icon_handle::IconHandle,
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::resolved_font_faces,
    },
};
use sottomano_system_readings::{
    desktop_windows_apps::desktop_entries::DesktopEntries,
    media_playback_audio::{
        mpris_players,
        mpris_players::{CommandOffer, CoverArtUrl, Media, Status, TrackTitle},
    },
    system_protocol_clients::dbus_desktop_buses::OwnerProcess,
};
use sottomano_toml_config::{Config, severity::Severity};

use self::track_hover_card::track_hover_card;
use super::player_group::{PlayerMessage, PlayerRowFromParent, SessionCoverArt};

pub const TRACK_NAME: &str = "Track";
const RAISE_PLAYER_HINT: &str = "bring the player's window forward";

pub(super) fn playback_state(media: &Media) -> StatusLook {
    if media.status == Status::Playing {
        StatusLook {
            severity: Severity::Good,
            ..StatusLook::default()
        }
    } else {
        StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        }
    }
}

pub(super) fn label_spans<'view>(config: &Config, media: &Media) -> Vec<Span<'view>> {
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
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum PlayingTrackMessage {
    Raise,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for PlayingTrackMessage {
    fn from(message: NodeStateMessage) -> Self {
        PlayingTrackMessage::State(message)
    }
}

impl PlayingTrack {
    pub fn sections(
        row_input: PlayerRowFromParent<'_>,
        desktop_entries: &DesktopEntries,
        clock: Clock,
    ) -> [Section; 2] {
        track_hover_card(row_input.media, desktop_entries, clock)
    }
}

#[derive(Clone, Copy)]
pub struct TrackFromParent<'parent> {
    pub row_input: PlayerRowFromParent<'parent>,
    pub desktop_entries: &'parent DesktopEntries,
}

impl PanelNode for PlayingTrack {
    type Message = PlayingTrackMessage;
    type FromParent<'parent> = TrackFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, PlayingTrackMessage> {
        fn value_view<'node>(
            config: &'node Config,
            row_input: PlayerRowFromParent<'node>,
        ) -> Element<'node, PlayingTrackMessage> {
            NodeValue::from(row_input.media).view(config, |media| {
                rich_text(label_spans(config, media))
                    .style(StatusLook::default().text_style())
                    .size(config.theme.font.text_size_px)
                    .into()
            })
        }

        fn icon_view<'node>(
            config: &Config,
            row_input: PlayerRowFromParent<'_>,
        ) -> Element<'node, PlayingTrackMessage> {
            let size = config.theme.font.icon_size_px;
            let look = match row_input.media.get() {
                Some(media) => playback_state(media),
                None => StatusLook::default(),
            };
            match &row_input.cover_art {
                SessionCoverArt::Loaded(art) => art.handle.view(size),
                SessionCoverArt::NotLoaded => status_glyph(
                    IconGlyph::from(Phosphor::VinylRecord(Weight::Regular)),
                    look,
                    size,
                ),
            }
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, from_parent.row_input))
                        .value(value_view(config, from_parent.row_input))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, from_parent.row_input))
                .value(value_view(config, from_parent.row_input))
                .pressed_by(self.gestures(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent.row_input),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, PlayingTrackMessage> {
        let Some(media) = from_parent.row_input.media.get() else {
            return NodeGestures::default();
        };
        if media.owner == OwnerProcess::Unidentified
            && media.capabilities.raise == CommandOffer::NotOffered
        {
            return NodeGestures::default();
        }
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed(RAISE_PLAYER_HINT),
                response: GestureResponse::Sends(PlayingTrackMessage::Raise),
            }],
        }
    }

    fn update(
        &mut self,
        message: PlayingTrackMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<PlayingTrackMessage> {
        match message {
            PlayingTrackMessage::Raise => NodeAction::None,
            PlayingTrackMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for PlayingTrack {
    fn name(&self) -> NodeName {
        NodeName::fixed(TRACK_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(PlayingTrack::sections(
                from_parent.row_input,
                from_parent.desktop_entries,
                clock,
            ))
    }
}
