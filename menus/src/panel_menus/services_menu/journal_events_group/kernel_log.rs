use std::time::SystemTime;

use iced::alignment::Horizontal;
use sottomano_surfaces::{
    background_runtime::{clock::Clock, terminal_command::TerminalCommand},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, SectionTable, SectionTitle, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::ValueCell,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::systemd_units_journal::journal_kernel_errors::{
    KernelOccurrence, live_kernel_occurrences,
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge},
        panel_node::{Held, Indicator, PanelNode, Presence, Press},
    },
    panel_menus::services_menu::journal_events_group::{
        JournalEventsInteraction, JournalEventsMessage, JournalScopeGroup, MESSAGE_CAP,
        RepeatedKernelMessage, shown_while_alerting,
    },
};

const HOVER_CARD_ROWS: usize = 15;

pub(super) const KERNEL_LOG_GLYPH: Phosphor = Phosphor::LinuxLogo(Weight::Regular);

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

pub(super) fn kernel_log_state(occurrences: &[KernelOccurrence]) -> StatusLook {
    StatusLook {
        severity: occurrences
            .iter()
            .map(|occurrence| occurrence.severity)
            .max()
            .unwrap_or_default(),
        ..StatusLook::default()
    }
}

pub(super) fn kernel_log_panel_visibility(occurrences: &[KernelOccurrence]) -> Presence {
    shown_while_alerting(occurrences.iter().map(|occurrence| occurrence.severity))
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

pub struct KernelLog<'model> {
    pub scope_group: &'model JournalScopeGroup,
    pub now: SystemTime,
}

impl<'model> PanelNode<'model> for KernelLog<'model> {
    type Message = JournalEventsMessage;
    type Interaction = JournalEventsInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Kernel log")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(KERNEL_LOG_GLYPH.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.scope_group
            .kernel
            .sections_described_by(|held_entries| {
                kernel_log_hover_card(&live_kernel_occurrences(held_entries, self.now))
            })
    }
}

impl<'model> Indicator<'model> for KernelLog<'model> {
    type Reading = Vec<RepeatedKernelMessage>;

    fn reading(&self) -> Held<'model, Vec<RepeatedKernelMessage>> {
        Held::from(&self.scope_group.kernel)
    }

    fn listed(&self, entries: &'model Vec<RepeatedKernelMessage>) -> Presence {
        kernel_log_panel_visibility(&live_kernel_occurrences(entries, self.now))
    }

    fn readout(
        &self,
        entries: &'model Vec<RepeatedKernelMessage>,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let occurrences = live_kernel_occurrences(entries, self.now);
        IndicatorReadout {
            badge: match occurrences
                .iter()
                .filter(|occurrence| occurrence.severity >= Severity::Warning)
                .count()
            {
                0 => ReadoutBadge::Unbadged,
                count => ReadoutBadge::Counted(count),
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        entries: &'model Vec<RepeatedKernelMessage>,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            "Kernel log",
            kernel_log_state(&live_kernel_occurrences(entries, self.now)),
        )
    }

    fn pressed(
        &self,
        entries: &'model Vec<RepeatedKernelMessage>,
        config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, JournalEventsInteraction> {
        let _occurrences = live_kernel_occurrences(entries, self.now);
        match gesture {
            MouseGesture::LeftClick => Press::Does {
                does: TerminalCommand::JOURNAL_PRESS_HINT,
                interaction: JournalEventsInteraction::OpenLog(TerminalCommand::journal(
                    config,
                    KernelOccurrence::follow_log_args(),
                )),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}
