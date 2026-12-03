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
    shell_theme::indicator_state::{Activity, IndicatorState, IndicatorStateTint},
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
    group_indicators::{
        group_indicator::{DescribeCard, GroupIndicator, IndicatorValue, PanelVisibility},
        indicator_drawing::IndicatorIcon,
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::media_menu::media_group::lyrics_indicator::karaoke_lyric_line::{
        INSTRUMENTAL_BREAK_MARK, KaraokeLyricLine, PlaybackPosition,
    },
};

const LINES_BEFORE_CURRENT: usize = 2;
const LINES_AFTER_CURRENT: usize = 3;

pub(crate) const TRACK_LYRICS_FALLBACK_GLYPH: IconGlyph =
    IconGlyph::Phosphor(Phosphor::MicrophoneSlash(Weight::Regular));

pub(super) fn track_lyrics_indicator(track_lyrics: &TrackLyrics) -> GroupIndicator<'_> {
    let (icon, state) = match track_lyrics {
        TrackLyrics::Synced(_) => (
            Phosphor::MicrophoneStage(Weight::Regular).into(),
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            },
        ),
        TrackLyrics::PlainOnly(_) | TrackLyrics::Instrumental | TrackLyrics::Missing => (
            TRACK_LYRICS_FALLBACK_GLYPH,
            IndicatorState {
                activity: Activity::Off,
                severity: Severity::Normal,
            },
        ),
    };
    GroupIndicator::glyph_only(TrackLyrics::NAME, icon, state).with_hover_card(Box::new(
        move |_| vec![lyrics_section(track_lyrics, Duration::ZERO)],
    ))
}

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

pub(super) fn current_lyric_line<'view>(
    config: &'view Config,
    media: &'view Media,
    timed_line: &'view TimedLyricLine,
    sampled_at: Instant,
) -> GroupIndicator<'view> {
    let icon = IndicatorIcon::IconGlyph {
        glyph: Phosphor::MicrophoneStage(Weight::Regular).into(),
        state: IndicatorState {
            activity: Activity::On,
            severity: Severity::Normal,
        },
    };
    let value = IndicatorValue::drawn(move |reveal| {
        let tinted = move |state| IndicatorStateTint {
            state,
            opacity: reveal,
        };
        KaraokeLyricLine::new(
            timed_line,
            PlaybackPosition {
                progress: media.progress,
                status: media.status,
                sampled_at,
            },
            &config.theme.font,
            KaraokeColors {
                sung: Box::new(move |theme| {
                    tinted(IndicatorState {
                        activity: Activity::On,
                        severity: Severity::Good,
                    })
                    .color(theme)
                }),
                unsung: Box::new(move |theme| {
                    tinted(IndicatorState {
                        activity: Activity::Off,
                        severity: Severity::Normal,
                    })
                    .color(theme)
                }),
            },
        )
        .into()
    });
    GroupIndicator::composed_pinnable("Lyrics", icon, value, Box::new(|_| Vec::new()))
}

pub(super) fn lyrics_row<'view>(
    config: &'view Config,
    lyrics_snapshot: &'view SubscribedSnapshot<TrackLyrics>,
    media: &'view Media,
    now: Instant,
) -> Option<GroupIndicator<'view>> {
    let lyrics_card: DescribeCard<'view> =
        Box::new(move |card_clock| lyrics_hover_card(lyrics_snapshot, media, card_clock));
    if let Some(timed_line) = singing_line(lyrics_snapshot, media, now) {
        return Some(
            current_lyric_line(config, media, timed_line, now).with_hover_card(lyrics_card),
        );
    }
    if lyrics_snapshot.awaits_first_delivery() {
        return None;
    }
    let lyrics_indicator = lyrics_snapshot.indicator(
        |held_snapshot| track_lyrics_indicator(held_snapshot),
        TRACK_LYRICS_FALLBACK_GLYPH,
    );
    (lyrics_indicator.panel_visibility == PanelVisibility::Shown)
        .then(|| lyrics_indicator.with_hover_card(lyrics_card))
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

#[cfg(test)]
mod tests {
    use sottomano_surfaces::hover_cards::keyed_record_table::KeyedTableRow;

    use super::*;

    fn verse_lines() -> TrackLyrics {
        TrackLyrics::synced_from_lrc(
            &(0..10)
                .map(|verse_index| format!("[00:{:02}.00]verse {verse_index}", verse_index * 5))
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }

    fn table_rows(track_lyrics: &TrackLyrics, played: Duration) -> Vec<&'static str> {
        let TrackLyrics::Synced(timed_lines) = track_lyrics else {
            panic!("test lyrics are synced");
        };
        synced_lyrics_table(track_lyrics, timed_lines, played)
            .rows
            .iter()
            .map(|table_row| match table_row {
                KeyedTableRow::GroupSeparator => "separator",
                _ => "line",
            })
            .collect()
    }

    #[test]
    fn past_current_and_upcoming_lines_are_separated() {
        assert_eq!(
            table_rows(&verse_lines(), Duration::from_secs(23)),
            [
                "line",
                "line",
                "separator",
                "line",
                "separator",
                "line",
                "line",
                "line"
            ]
        );
    }

    #[test]
    fn before_the_first_line_only_upcoming_lines_show() {
        let track_lyrics = TrackLyrics::synced_from_lrc("[00:10.00]first\n[00:20.00]second");
        assert_eq!(
            table_rows(&track_lyrics, Duration::from_secs(1)),
            ["line", "line"]
        );
    }
}
