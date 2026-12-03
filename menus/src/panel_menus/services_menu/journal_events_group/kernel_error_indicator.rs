use std::time::SystemTime;

use iced::alignment::Horizontal;
use sottomano_surfaces::{
    background_runtime::terminal_command::TerminalCommand,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTable, SectionTitle, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::ValueCell,
    },
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::{
    system_protocol_clients::journal_follow::unexpired_events,
    systemd_units_journal::journal_kernel_errors::{KernelEntry, KernelOccurrence},
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, PanelVisibility},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    },
    panel_menus::services_menu::journal_events_group::{
        JournalEventsInteraction, JournalScopeGroup, MESSAGE_CAP, shown_while_alerting,
    },
};

const HOVER_CARD_ROWS: usize = 15;

pub(super) const KERNEL_LOG_GLYPH: Phosphor = Phosphor::LinuxLogo(Weight::Regular);

impl JournalScopeGroup {
    pub(super) fn wired_kernel_log_indicator<'view>(
        &'view self,
        config: &Config,
        kernel_indicator: GroupIndicator<'view>,
        now: SystemTime,
    ) -> GroupIndicator<'view> {
        kernel_indicator
            .on_press(
                TerminalCommand::JOURNAL_PRESS_HINT,
                JournalEventsInteraction::OpenLog(TerminalCommand::journal(
                    config,
                    KernelOccurrence::follow_log_args(),
                )),
            )
            .with_hover_card(Box::new(move |_| {
                self.kernel.sections_described_by(|held_entries| {
                    kernel_log_hover_card(&live_kernel_occurrences(held_entries, now))
                })
            }))
    }
}

fn kernel_occurrence_table_row(kernel_occurrence: &KernelOccurrence) -> TableRecord<2> {
    let message: String = kernel_occurrence
        .message
        .chars()
        .take(MESSAGE_CAP)
        .collect();
    let at = ValueCell::Time {
        at: kernel_occurrence.latest.into(),
        format: LocalizedTimeFormat::TimeOfDay,
    };
    TableRecord::with_cells(
        at,
        [
            ValueCell::Hint(kernel_occurrence.count.to_string()),
            message.into(),
        ],
    )
    .level(kernel_occurrence.severity)
}

pub(super) fn live_kernel_occurrences(
    entries: &[KernelEntry],
    now: SystemTime,
) -> Vec<KernelOccurrence> {
    KernelOccurrence::merged_oldest_first(unexpired_events(entries, now))
}

pub(super) fn kernel_log_state(occurrences: &[KernelOccurrence]) -> IndicatorState {
    IndicatorState {
        activity: Activity::On,
        severity: occurrences
            .iter()
            .map(|occurrence| occurrence.severity)
            .max()
            .unwrap_or_default(),
    }
}

pub(super) fn kernel_log_panel_visibility(occurrences: &[KernelOccurrence]) -> PanelVisibility {
    shown_while_alerting(occurrences.iter().map(|occurrence| occurrence.severity))
}

pub(super) fn kernel_log_indicator<'view>(
    occurrences: Vec<KernelOccurrence>,
) -> GroupIndicator<'view> {
    let warning_count = occurrences
        .iter()
        .filter(|occurrence| occurrence.severity >= Severity::Warning)
        .count();
    let badge = match warning_count {
        0 => ReadoutBadge::Unbadged,
        count => ReadoutBadge::Counted(count),
    };
    GroupIndicator::glyph_only(
        "Kernel log",
        KERNEL_LOG_GLYPH.into(),
        kernel_log_state(&occurrences),
    )
    .with_readout(IndicatorReadout {
        label: ReadoutLabel::Unlabeled,
        gauge: ReadoutGauge::Ungauged,
        badge,
    })
    .with_panel_visibility(kernel_log_panel_visibility(&occurrences))
    .with_hover_card(Box::new(move |_| kernel_log_hover_card(&occurrences)))
}

pub(super) fn kernel_log_hover_card(occurrences: &[KernelOccurrence]) -> Vec<Section> {
    vec![Section::new(
        SectionTitle::captioned(
            "Messages",
            "Kernel messages at warning or worse in the last hour, repeats merged.",
        ),
        kernel_message_table(occurrences),
    )]
}

fn kernel_message_table(occurrences: &[KernelOccurrence]) -> SectionTable {
    let hidden_notice = occurrences
        .len()
        .checked_sub(HOVER_CARD_ROWS)
        .filter(|hidden| *hidden > 0)
        .map(|hidden| {
            TableRecord::with_cells(
                "",
                [
                    ValueCell::Blank,
                    format!("{hidden} earlier not shown").into(),
                ],
            )
        });
    headed_table(
        [
            ColumnHeading::titled("Count"),
            ColumnHeading::titled("Message").align_x(Horizontal::Left),
        ],
        hidden_notice.into_iter().chain(
            occurrences
                .iter()
                .rev()
                .take(HOVER_CARD_ROWS)
                .rev()
                .map(kernel_occurrence_table_row),
        ),
    )
}

#[cfg(test)]
mod tests {
    use std::{iter::once, time::Duration};

    use super::*;

    fn kernel_occurrences_at(severities: &[Severity]) -> Vec<KernelOccurrence> {
        let entries: Vec<KernelEntry> = severities
            .iter()
            .enumerate()
            .map(|(message_index, severity)| KernelEntry {
                at: SystemTime::UNIX_EPOCH,
                message: format!("message {message_index}"),
                severity: *severity,
            })
            .collect();
        KernelOccurrence::merged_oldest_first(&entries)
    }

    #[test]
    fn kernel_log_hidden_until_an_entry_reaches_warning() {
        assert_eq!(
            kernel_log_panel_visibility(&kernel_occurrences_at(&[
                Severity::Normal,
                Severity::Quiet
            ])),
            PanelVisibility::Hidden
        );
        assert_eq!(
            kernel_log_panel_visibility(&kernel_occurrences_at(&[
                Severity::Normal,
                Severity::Warning
            ])),
            PanelVisibility::Shown
        );
    }

    #[test]
    fn hover_card_lists_latest_messages_oldest_first_after_a_hidden_notice() {
        let entries: Vec<KernelEntry> = (0..17)
            .rev()
            .map(|secs| KernelEntry {
                at: SystemTime::UNIX_EPOCH + Duration::from_secs(secs),
                message: format!("message {secs}"),
                severity: Severity::Critical,
            })
            .collect();
        let errors = KernelOccurrence::merged_oldest_first(&entries);
        let table = kernel_message_table(&errors);
        let values: Vec<ValueCell> = table
            .records()
            .filter_map(|record| record.cells.get(1).cloned())
            .collect();
        let expected: Vec<ValueCell> = once("2 earlier not shown".to_string())
            .chain((2..17).map(|secs| format!("message {secs}")))
            .map(ValueCell::from)
            .collect();
        assert_eq!(values, expected);
    }
}
