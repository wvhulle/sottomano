mod karaoke_lyric_line;

use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
    time::{Duration, Instant},
};

use corredo::{changing_text::KaraokeColors, popovers::ControlledValue};
use iced::{Element, alignment::Horizontal};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, SectionTable, headed_grouped_table,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::ValueCell,
    },
    indicator_keys::player_indicators::PlayerIndicatorKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    Source,
    media_playback_audio::{
        lrclib_synced_lyrics::{LyricsQuery, TimedLyricLine, TrackLyrics, TrackLyricsSource},
        mpris_players::Media,
    },
};
use sottomano_toml_config::Config;

use self::karaoke_lyric_line::{INSTRUMENTAL_BREAK_MARK, KaraokeLyricLine, PlaybackPosition};
use super::player_group::{PlayerGroup, PlayerIndicatorMessage, PlayerInput};

const LINES_BEFORE_CURRENT: usize = 2;
const LINES_AFTER_CURRENT: usize = 3;

pub enum TrackLyricsLookup {
    Unqueried,
    Queried {
        query: LyricsQuery,
        lyrics: Box<LatestSourceValue<TrackLyricsSource>>,
    },
}

fn sung_text(timed_line: &TimedLyricLine) -> &str {
    if timed_line.text.is_empty() {
        INSTRUMENTAL_BREAK_MARK
    } else {
        &timed_line.text
    }
}

fn lyrics_section(track_lyrics: &TrackLyrics, played: Duration) -> SectionBody {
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

fn singing_line<'view>(
    lyrics_snapshot: &'view LatestSourceValue<TrackLyricsSource>,
    media: &Media,
    sampled_at: Instant,
) -> Option<&'view TimedLyricLine> {
    let played = media.progress.played(media.status, sampled_at)?;
    lyrics_snapshot.get()?.current_line(played)
}

fn played_lyrics_section(
    lyrics_snapshot: &LatestSourceValue<TrackLyricsSource>,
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
    pub state: ChildState,
    pub sections: BTreeMap<TrackLyricSection, SectionNode<TrackLyricLine>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackLyricSection {
    Lyrics,
}

impl Default for TrackLyricLine {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                TrackLyricSection::Lyrics,
                SectionNode::<TrackLyricLine> {
                    title: TrackLyricsSource::NAME,
                    presence: |_node, input| match &input.readings.lyrics {
                        TrackLyricsLookup::Queried { .. } => Presence::Listed,
                        TrackLyricsLookup::Unqueried => Presence::Unlisted,
                    },
                    draw: |_node, input, _config, clock| match &input.readings.lyrics {
                        TrackLyricsLookup::Queried { lyrics, .. } => {
                            match input.readings.media.get() {
                                Some(media) => played_lyrics_section(lyrics, media, clock),
                                None => lyrics.section(|_| SectionBody {
                                    caption: Caption::Uncaptioned,
                                    content: SectionContent::Paragraph(
                                        "no track is playing".into(),
                                    ),
                                }),
                            }
                        }
                        TrackLyricsLookup::Unqueried => {
                            LatestSourceValue::<TrackLyricsSource>::default().section(|_| {
                                SectionBody {
                                    caption: Caption::Uncaptioned,
                                    content: SectionContent::Paragraph(
                                        "no track is playing".into(),
                                    ),
                                }
                            })
                        }
                    },
                },
            )]),
        }
    }
}

impl Display for TrackLyricLine {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        PlayerIndicatorKey::Lyrics.fmt(formatter)
    }
}

impl Index<TrackLyricSection> for TrackLyricLine {
    type Output = SectionNode<TrackLyricLine>;

    fn index(&self, section: TrackLyricSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for TrackLyricLine {
    type ChildKey = TrackLyricSection;
    type Child = SectionNode<TrackLyricLine>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = PlayerInput<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = TrackLyricSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<PlayerGroup> for TrackLyricLine {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: PlayerInput<'_>, _clock: Clock) -> Presence {
        match &input.readings.lyrics {
            TrackLyricsLookup::Queried { lyrics, .. }
                if input.readings.media.get().is_some() && !lyrics.awaits_first_value() =>
            {
                Presence::Listed
            }
            TrackLyricsLookup::Queried { .. } | TrackLyricsLookup::Unqueried => Presence::Unlisted,
        }
    }
    fn icon<'node>(
        &'node self,
        input: PlayerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, PlayerIndicatorMessage> {
        let size = config.theme.font.icon_size_px;
        let held_lyrics = match &input.readings.lyrics {
            TrackLyricsLookup::Queried { lyrics, .. } => lyrics.get(),
            TrackLyricsLookup::Unqueried => None,
        };
        match held_lyrics {
            Some(TrackLyrics::Synced(_)) => status_glyph(
                IconGlyph::from(Phosphor::MicrophoneStage(Weight::Regular)),
                StatusLook::default(),
                size,
            ),
            Some(TrackLyrics::PlainOnly(_) | TrackLyrics::Instrumental | TrackLyrics::Missing)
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
    fn value<'node>(
        &'node self,
        input: PlayerInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, PlayerIndicatorMessage> {
        let instant = clock.instant;
        let TrackLyricsLookup::Queried { lyrics, .. } = &input.readings.lyrics else {
            return ControlledValue::Absent;
        };
        let Some(media) = input.readings.media.get() else {
            return ControlledValue::Absent;
        };
        let Some(timed_line) = singing_line(lyrics, media, instant) else {
            return ControlledValue::Absent;
        };
        ControlledValue::Uncontrolled(
            KaraokeLyricLine::new(
                timed_line,
                PlaybackPosition {
                    progress: media.progress,
                    status: media.status,
                    sampled_at: instant,
                },
                &config.theme.font,
                KaraokeColors {
                    sung: StatusLook::default().glyph_color(),
                    unsung: StatusLook {
                        activity: Activity::Off,
                        ..StatusLook::default()
                    }
                    .glyph_color(),
                },
            )
            .into(),
        )
    }
}
