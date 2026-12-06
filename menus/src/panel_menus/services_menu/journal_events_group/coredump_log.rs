use std::time::SystemTime;

use iced::alignment::Horizontal;
use sottomano_surfaces::{
    background_runtime::{clock::Clock, terminal_command::TerminalCommand},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, SectionTitle, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::ValueCell,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    system_protocol_clients::journal_follow::unexpired_events,
    systemd_units_journal::journal_coredumps::{CoredumpEntry, CoredumpOwner},
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge},
        panel_node::{Held, Indicator, PanelNode, Presence, Press},
    },
    panel_menus::services_menu::journal_events_group::{
        JournalEventsInteraction, JournalEventsMessage, JournalScopeGroup, shown_while_alerting,
    },
};

fn coredump_entry_table_row(coredump_entry: &CoredumpEntry) -> TableRecord<4> {
    TableRecord::with_cells(
        ValueCell::Time {
            at: coredump_entry.at.into(),
            format: LocalizedTimeFormat::TimeOfDay,
        },
        [
            coredump_entry.command.clone().into(),
            coredump_entry.signal.to_string().into(),
            coredump_entry.pid.to_string().into(),
            match &coredump_entry.unit {
                CoredumpOwner::Unit(unit) => unit.name().into(),
                CoredumpOwner::OutsideUnits => ValueCell::Blank,
            },
        ],
    )
    .level(coredump_entry.severity)
}

pub(super) const COREDUMP_LOG_GLYPH: Phosphor = Phosphor::Bug(Weight::Regular);

pub(super) fn live_coredumps(entries: &[CoredumpEntry], now: SystemTime) -> Vec<CoredumpEntry> {
    unexpired_events(entries, now).cloned().collect()
}

pub(super) fn coredump_log_state(entries: &[CoredumpEntry]) -> StatusLook {
    StatusLook {
        severity: entries
            .iter()
            .map(|entry| entry.severity)
            .max()
            .unwrap_or_default(),
        ..StatusLook::default()
    }
}

pub(super) fn coredump_log_panel_visibility(entries: &[CoredumpEntry]) -> Presence {
    shown_while_alerting(entries.iter().map(|entry| entry.severity))
}

pub(super) fn coredump_log_hover_card(entries: &[CoredumpEntry]) -> Vec<Section> {
    vec![Section::new(
        SectionTitle::captioned(
            "Coredumps",
            "Programs that crashed in the last hour, as recorded by systemd-coredump.",
        ),
        headed_table(
            [
                ColumnHeading::titled("Process").align_x(Horizontal::Left),
                ColumnHeading::titled("Signal").align_x(Horizontal::Left),
                ColumnHeading::titled("PID"),
                ColumnHeading::titled("Unit").align_x(Horizontal::Left),
            ],
            entries.iter().map(coredump_entry_table_row),
        ),
    )]
}

pub struct CoredumpLog<'model> {
    pub scope_group: &'model JournalScopeGroup,
    pub now: SystemTime,
}

impl<'model> PanelNode<'model> for CoredumpLog<'model> {
    type Message = JournalEventsMessage;
    type Interaction = JournalEventsInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Coredumps")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(COREDUMP_LOG_GLYPH.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.scope_group
            .coredumps
            .sections_described_by(|held_entries| {
                coredump_log_hover_card(&live_coredumps(held_entries, self.now))
            })
    }
}

impl<'model> Indicator<'model> for CoredumpLog<'model> {
    type Reading = Vec<CoredumpEntry>;

    fn reading(&self) -> Held<'model, Vec<CoredumpEntry>> {
        Held::from(&self.scope_group.coredumps)
    }

    fn listed(&self, entries: &'model Vec<CoredumpEntry>) -> Presence {
        coredump_log_panel_visibility(&live_coredumps(entries, self.now))
    }

    fn readout(
        &self,
        entries: &'model Vec<CoredumpEntry>,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let occurrences = live_coredumps(entries, self.now);
        IndicatorReadout {
            badge: match occurrences.len() {
                0 => ReadoutBadge::Unbadged,
                count => ReadoutBadge::Counted(count),
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        entries: &'model Vec<CoredumpEntry>,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            "Coredumps",
            coredump_log_state(&live_coredumps(entries, self.now)),
        )
    }

    fn pressed(
        &self,
        entries: &'model Vec<CoredumpEntry>,
        config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, JournalEventsInteraction> {
        let _occurrences = live_coredumps(entries, self.now);
        match gesture {
            MouseGesture::LeftClick => Press::Does {
                does: TerminalCommand::JOURNAL_PRESS_HINT,
                interaction: JournalEventsInteraction::OpenLog(TerminalCommand::journal(
                    config,
                    CoredumpEntry::follow_log_args(),
                )),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}
