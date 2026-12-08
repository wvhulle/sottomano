use sottomano_panel_nodes::group_indicators::node_tree::{CardedNode, GroupState};
use sottomano_surfaces::hover_cards::hover_card_body::{
    Caption, Section, SectionBody, SectionContent, hover_card_source_delivery::HoverCard,
};
mod karaoke_lyric_line;

use std::time::{Duration, Instant};

use corredo::{
    changing_text::KaraokeColors,
    popovers::{MenuRow, MenuRowContent},
};
use iced::{Element, alignment::Horizontal, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        DrawPlacement, IndicatorState, NodeAction, NodeStateMessage, PanelItem, PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionTable, headed_grouped_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::ValueCell,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    SnapshotSource,
    media_playback_audio::{
        lrclib_synced_lyrics::{LyricsQuery, TimedLyricLine, TrackLyrics},
        mpris_players::Media,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use self::karaoke_lyric_line::{INSTRUMENTAL_BREAK_MARK, KaraokeLyricLine, PlaybackPosition};
use super::player_group::PlayerReadings;

const LINES_BEFORE_CURRENT: usize = 2;
const LINES_AFTER_CURRENT: usize = 3;

pub enum TrackLyricsLookup {
    Unqueried,
    Queried {
        query: LyricsQuery,
        lyrics: SubscribedSnapshot<TrackLyrics>,
    },
}

fn sung_text(timed_line: &TimedLyricLine) -> &str {
    if timed_line.text.is_empty() {
        INSTRUMENTAL_BREAK_MARK
    } else {
        &timed_line.text
    }
}

pub(super) fn lyrics_section(track_lyrics: &TrackLyrics, played: Duration) -> SectionBody {
    let TrackLyrics::Synced(timed_lines) = track_lyrics else {
        let lookup_outcome = match track_lyrics {
            TrackLyrics::PlainOnly(_) => "LRCLIB has only unsynced lyrics for this track",
            TrackLyrics::Instrumental => "LRCLIB lists this track as instrumental",
            TrackLyrics::Missing | TrackLyrics::Synced(_) => "LRCLIB has no lyrics for this track",
        };
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph(lookup_outcome.into()),
        };
    };
    SectionBody::from(synced_lyrics_table(track_lyrics, timed_lines, played))
}

fn synced_lyrics_table(
    track_lyrics: &TrackLyrics,
    timed_lines: &[TimedLyricLine],
    played: Duration,
) -> SectionTable {
    let current_index = track_lyrics.current_line_index(played);
    let upcoming_start = current_index.map_or(0, |index| index + 1);
    #[expect(
        clippy::disallowed_methods,
        reason = "near the first line fewer than LINES_BEFORE_CURRENT earlier lines exist, so the \
                  window starts at the first line"
    )]
    let past_start = current_index
        .unwrap_or_default()
        .saturating_sub(LINES_BEFORE_CURRENT);
    let lyric_record = |timed_line: &TimedLyricLine, lyric_cell: fn(String) -> ValueCell| {
        TableRecord::with_cells(
            ValueCell::duration(timed_line.starts_at),
            [lyric_cell(sung_text(timed_line).to_owned())],
        )
    };
    let past_records: Vec<_> = timed_lines
        .iter()
        .take(current_index.unwrap_or_default())
        .skip(past_start)
        .map(|timed_line| lyric_record(timed_line, ValueCell::Hint))
        .collect();
    let current_records: Vec<_> = current_index
        .and_then(|index| timed_lines.get(index))
        .map(|timed_line| lyric_record(timed_line, ValueCell::Text))
        .into_iter()
        .collect();
    let upcoming_records: Vec<_> = timed_lines
        .iter()
        .skip(upcoming_start)
        .take(LINES_AFTER_CURRENT)
        .map(|timed_line| lyric_record(timed_line, ValueCell::Hint))
        .collect();
    headed_grouped_table(
        [ColumnHeading::untitled().align_x(Horizontal::Left)],
        [past_records, current_records, upcoming_records],
    )
}

pub(super) fn singing_line<'view>(
    lyrics_snapshot: &'view SubscribedSnapshot<TrackLyrics>,
    media: &Media,
    sampled_at: Instant,
) -> Option<&'view TimedLyricLine> {
    let played = media.progress.played(media.status, sampled_at)?;
    lyrics_snapshot.get()?.current_line(played)
}

fn played_lyrics_section(
    lyrics_snapshot: &SubscribedSnapshot<TrackLyrics>,
    media: &Media,
    clock: Clock,
) -> Section {
    lyrics_snapshot.section(|track_lyrics| {
        match media.progress.played(media.status, clock.instant) {
            Some(played) => lyrics_section(track_lyrics, played),
            None => SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph(
                    "the player reports no playback position".into(),
                ),
            },
        }
    })
}

pub struct TrackLyricLine {
    pub state: IndicatorState,
}

impl TrackLyricLine {}

impl PanelNode for TrackLyricLine {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent PlayerReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            clock: Clock,
            readings: &'node PlayerReadings,
        ) -> Element<'node, NodeStateMessage> {
            let instant = clock.instant;
            let TrackLyricsLookup::Queried { lyrics, .. } = &readings.lyrics else {
                return Space::new().into();
            };
            let Some(media) = readings.media.get() else {
                return Space::new().into();
            };
            let Some(timed_line) = singing_line(lyrics, media, instant) else {
                return Space::new().into();
            };
            KaraokeLyricLine::new(
                timed_line,
                PlaybackPosition {
                    progress: media.progress,
                    status: media.status,
                    sampled_at: instant,
                },
                &config.theme.font,
                KaraokeColors {
                    sung: Box::new(
                        StatusLook {
                            severity: Severity::Good,
                            ..StatusLook::default()
                        }
                        .glyph_color(),
                    ),
                    unsung: Box::new(
                        StatusLook {
                            activity: Activity::Off,
                            ..StatusLook::default()
                        }
                        .glyph_color(),
                    ),
                },
            )
            .into()
        }

        fn icon_view<'node>(
            config: &Config,
            readings: &PlayerReadings,
        ) -> Element<'node, NodeStateMessage> {
            let size = config.theme.font.icon_size_px;
            let held_lyrics = match &readings.lyrics {
                TrackLyricsLookup::Queried { lyrics, .. } => lyrics.get(),
                TrackLyricsLookup::Unqueried => None,
            };
            match held_lyrics {
                Some(TrackLyrics::Synced(_)) => status_glyph(
                    IconGlyph::from(Phosphor::MicrophoneStage(Weight::Regular)),
                    StatusLook::default(),
                    size,
                ),
                Some(
                    TrackLyrics::PlainOnly(_) | TrackLyrics::Instrumental | TrackLyrics::Missing,
                )
                | None => status_glyph(
                    IconGlyph::from(Phosphor::MicrophoneSlash(Weight::Regular)),
                    StatusLook {
                        activity: Activity::Off,
                        ..StatusLook::default()
                    },
                    size,
                ),
            }
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, from_parent))
                    .value(value_view(config, clock, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, from_parent))
                .value(value_view(config, clock, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, clock, from_parent),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for TrackLyricLine {
    fn name(&self) -> NodeName {
        NodeName::fixed(TrackLyrics::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let readings = from_parent;
        let sections: Vec<Section> = match &readings.lyrics {
            TrackLyricsLookup::Queried { lyrics, .. } => match readings.media.get() {
                Some(media) => vec![played_lyrics_section(lyrics, media, clock)],
                None => vec![lyrics.section(|_| SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Paragraph("no track is playing".into()),
                })],
            },
            TrackLyricsLookup::Unqueried => Vec::new(),
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
