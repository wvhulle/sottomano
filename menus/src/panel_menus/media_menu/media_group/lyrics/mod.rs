use sottomano_surfaces::indicator_group_identity::NodeName;

use super::{MediaInteraction, MediaMessage, player_group::PlayerGroup};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::IndicatorFace,
    panel_node::{Held, Indicator, PanelNode, ValuePlace, ValueView},
};
mod karaoke_lyric_line;
use std::time::{Duration, Instant};

use corredo::changing_text::KaraokeColors;
use iced::alignment::Horizontal;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionTable, SectionWidget, headed_grouped_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::ValueCell,
    },
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    SnapshotSource,
    media_playback_audio::{
        lrclib_synced_lyrics::{TimedLyricLine, TrackLyrics},
        mpris_players::Media,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    group_indicators::{indicator_drawing::NodeIcon, subscribed_snapshot::SubscribedSnapshot},
    panel_menus::media_menu::media_group::lyrics::karaoke_lyric_line::{
        INSTRUMENTAL_BREAK_MARK, KaraokeLyricLine, PlaybackPosition,
    },
};

const LINES_BEFORE_CURRENT: usize = 2;
const LINES_AFTER_CURRENT: usize = 3;

pub(crate) const TRACK_LYRICS_FALLBACK_GLYPH: IconGlyph =
    IconGlyph::Phosphor(Phosphor::MicrophoneSlash(Weight::Regular));

fn sung_text(timed_line: &TimedLyricLine) -> &str {
    if timed_line.text.is_empty() {
        INSTRUMENTAL_BREAK_MARK
    } else {
        &timed_line.text
    }
}

pub(super) fn lyrics_section(track_lyrics: &TrackLyrics, played: Duration) -> Section {
    let TrackLyrics::Synced(timed_lines) = track_lyrics else {
        let lookup_outcome = match track_lyrics {
            TrackLyrics::PlainOnly(_) => "LRCLIB has only unsynced lyrics for this track",
            TrackLyrics::Instrumental => "LRCLIB lists this track as instrumental",
            TrackLyrics::Missing | TrackLyrics::Synced(_) => "LRCLIB has no lyrics for this track",
        };
        return Section::new("Lookup", SectionWidget::paragraph(lookup_outcome));
    };
    Section::new(
        "Lines",
        synced_lyrics_table(track_lyrics, timed_lines, played),
    )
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

fn lyrics_hover_card(
    lyrics_snapshot: &SubscribedSnapshot<TrackLyrics>,
    media: &Media,
    clock: Clock,
) -> Vec<Section> {
    let Some(track_lyrics) = lyrics_snapshot.get() else {
        return lyrics_snapshot
            .sections_described_by(|snapshot| vec![lyrics_section(snapshot, Duration::ZERO)]);
    };
    let Some(played) = media.progress.played(media.status, clock.instant) else {
        return Vec::new();
    };
    lyrics_snapshot.hover_card_with(vec![lyrics_section(track_lyrics, played)])
}

pub struct TrackLyricLine<'model> {
    pub player: PlayerGroup<'model>,
    pub lyrics: &'model SubscribedSnapshot<TrackLyrics>,
}

impl<'model> PanelNode<'model> for TrackLyricLine<'model> {
    type Message = MediaMessage;
    type Interaction = MediaInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(TrackLyrics::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(match self.lyrics.get() {
            Some(TrackLyrics::Synced(_)) => Phosphor::MicrophoneStage(Weight::Regular).into(),
            Some(TrackLyrics::PlainOnly(_) | TrackLyrics::Instrumental | TrackLyrics::Missing)
            | None => TRACK_LYRICS_FALLBACK_GLYPH,
        })
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        lyrics_hover_card(self.lyrics, self.player.media, clock)
    }
}

impl<'model> Indicator<'model> for TrackLyricLine<'model> {
    type Reading = TrackLyrics;

    fn reading(&self) -> Held<'model, TrackLyrics> {
        if self.lyrics.awaits_first_delivery() {
            return Held::from(self.lyrics).unlisted_while_absent();
        }
        Held::from(self.lyrics)
    }

    fn alert(
        &self,
        track_lyrics: &'model TrackLyrics,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            TrackLyrics::NAME,
            match track_lyrics {
                TrackLyrics::Synced(_) => StatusLook::default(),
                TrackLyrics::PlainOnly(_) | TrackLyrics::Instrumental | TrackLyrics::Missing => {
                    StatusLook {
                        activity: Activity::Off,
                        ..StatusLook::default()
                    }
                }
            },
        )
    }

    fn value_view(
        &self,
        _track_lyrics: &'model TrackLyrics,
        _face: &IndicatorFace,
        config: &'model Config,
        _place: ValuePlace,
        clock: Clock,
    ) -> ValueView<'model, MediaInteraction> {
        let media = self.player.media;
        let Some(timed_line) = singing_line(self.lyrics, media, clock.instant) else {
            return ValueView::Empty;
        };
        ValueView::Shown(
            KaraokeLyricLine::new(
                timed_line,
                PlaybackPosition {
                    progress: media.progress,
                    status: media.status,
                    sampled_at: clock.instant,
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
            .into(),
        )
    }
}
