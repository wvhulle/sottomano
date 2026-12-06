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
    systemd_units_journal::journal_oom_kills::{OomKillEntry, OomKiller},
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

fn oom_kill_entry_table_row(oom_kill_entry: &OomKillEntry) -> TableRecord<2> {
    let killer = match oom_kill_entry.killer {
        OomKiller::Kernel => "kernel",
        OomKiller::Oomd => "systemd-oomd",
    };
    TableRecord::with_cells(
        ValueCell::Time {
            at: oom_kill_entry.at.into(),
            format: LocalizedTimeFormat::TimeOfDay,
        },
        [oom_kill_entry.unit.name().into(), killer.into()],
    )
    .level(oom_kill_entry.severity)
}

pub(super) const OOM_KILL_LOG_GLYPH: Phosphor = Phosphor::Memory(Weight::Regular);

pub(super) fn live_oom_kills(entries: &[OomKillEntry], now: SystemTime) -> Vec<OomKillEntry> {
    unexpired_events(entries, now).cloned().collect()
}

pub(super) fn oom_kill_log_state(entries: &[OomKillEntry]) -> StatusLook {
    StatusLook {
        severity: entries
            .iter()
            .map(|entry| entry.severity)
            .max()
            .unwrap_or_default(),
        ..StatusLook::default()
    }
}

pub(super) fn oom_kill_log_panel_visibility(entries: &[OomKillEntry]) -> Presence {
    shown_while_alerting(entries.iter().map(|entry| entry.severity))
}

pub(super) fn oom_kill_log_hover_card(entries: &[OomKillEntry]) -> Vec<Section> {
    vec![Section::new(
        SectionTitle::captioned(
            "OOM kills",
            "Units whose processes were killed for lack of memory in the last hour.",
        ),
        headed_table(
            [
                ColumnHeading::titled("Unit").align_x(Horizontal::Left),
                ColumnHeading::titled("Killed by").align_x(Horizontal::Left),
            ],
            entries.iter().map(oom_kill_entry_table_row),
        ),
    )]
}

pub struct OomKillLog<'model> {
    pub scope_group: &'model JournalScopeGroup,
    pub now: SystemTime,
}

impl<'model> PanelNode<'model> for OomKillLog<'model> {
    type Message = JournalEventsMessage;
    type Interaction = JournalEventsInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("OOM kills")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(OOM_KILL_LOG_GLYPH.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.scope_group
            .oom_kills
            .sections_described_by(|held_entries| {
                oom_kill_log_hover_card(&live_oom_kills(held_entries, self.now))
            })
    }
}

impl<'model> Indicator<'model> for OomKillLog<'model> {
    type Reading = Vec<OomKillEntry>;

    fn reading(&self) -> Held<'model, Vec<OomKillEntry>> {
        Held::from(&self.scope_group.oom_kills)
    }

    fn listed(&self, entries: &'model Vec<OomKillEntry>) -> Presence {
        oom_kill_log_panel_visibility(&live_oom_kills(entries, self.now))
    }

    fn readout(
        &self,
        entries: &'model Vec<OomKillEntry>,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let occurrences = live_oom_kills(entries, self.now);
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
        entries: &'model Vec<OomKillEntry>,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            "OOM kills",
            oom_kill_log_state(&live_oom_kills(entries, self.now)),
        )
    }

    fn pressed(
        &self,
        entries: &'model Vec<OomKillEntry>,
        config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, JournalEventsInteraction> {
        let _occurrences = live_oom_kills(entries, self.now);
        match gesture {
            MouseGesture::LeftClick => Press::Does {
                does: TerminalCommand::JOURNAL_PRESS_HINT,
                interaction: JournalEventsInteraction::OpenLog(TerminalCommand::journal(
                    config,
                    OomKillEntry::follow_log_args(),
                )),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}
