use std::time::SystemTime;

use sottomano_surfaces::{
    background_runtime::terminal_command::TerminalCommand,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::systemd_units_journal::{
    SystemdUnitScope,
    journal_coredumps::CoredumpEntry,
    journal_kernel_errors::{RepeatedKernelMessage, live_kernel_occurrences},
    journal_oom_kills::OomKillEntry,
    journal_service_errors::ServiceErrorEntry,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        group_indicator::GroupIndicator, indicator_group_content::IndicatorGroupContent,
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::services_menu::journal_events_group::{
        JournalEventsInteraction,
        coredump_indicator::{COREDUMP_LOG_GLYPH, coredump_log_indicator, live_coredumps},
        kernel_error_indicator::{KERNEL_LOG_GLYPH, kernel_log_indicator},
        oom_kill_indicator::{OOM_KILL_LOG_GLYPH, live_oom_kills, oom_kill_log_indicator},
        service_error_indicator::{
            SERVICE_ERRORS_GLYPH, live_service_errors, service_errors_indicator,
        },
    },
};

pub struct JournalScopeGroup {
    pub(super) unit_scope: SystemdUnitScope,
    pub(super) kernel: SubscribedSnapshot<Vec<RepeatedKernelMessage>>,
    pub(super) service_errors: SubscribedSnapshot<Vec<ServiceErrorEntry>>,
    pub(super) coredumps: SubscribedSnapshot<Vec<CoredumpEntry>>,
    pub(super) oom_kills: SubscribedSnapshot<Vec<OomKillEntry>>,
}

impl JournalScopeGroup {
    const fn family(&self) -> IndicatorGroupFamily {
        match self.unit_scope {
            SystemdUnitScope::SystemWide => IndicatorGroupFamily::SystemJournal,
            SystemdUnitScope::UserSession => IndicatorGroupFamily::UserJournal,
        }
    }

    pub(super) fn group_content<'view>(
        &'view self,
        config: &'view Config,
        now: SystemTime,
    ) -> IndicatorGroupContent<'view> {
        let indicator_rows = move || {
            [
                self.kernel_log_rows(config, now),
                self.service_errors_rows(config, now),
                self.coredump_log_rows(config, now),
                self.oom_kill_log_rows(config, now),
            ]
            .into_iter()
            .flatten()
            .collect()
        };
        IndicatorGroupContent::expandable(
            self.family(),
            GroupIndicator::glyph_only(self.family().title(), self.icon()),
            indicator_rows,
        )
    }

    fn kernel_log_rows<'view>(
        &'view self,
        config: &'view Config,
        now: SystemTime,
    ) -> Vec<GroupIndicator<'view>> {
        self.kernel.indicator_rows(
            |held_entries| {
                self.wired_kernel_log_indicator(
                    config,
                    kernel_log_indicator(live_kernel_occurrences(held_entries, now)),
                    now,
                )
                .when_shown()
            },
            KERNEL_LOG_GLYPH.into(),
        )
    }

    fn service_errors_rows<'view>(
        &'view self,
        config: &'view Config,
        now: SystemTime,
    ) -> Vec<GroupIndicator<'view>> {
        self.service_errors.indicator_rows(
            |held_entries| {
                let live_errors = live_service_errors(held_entries, now);
                let service_errors_row = service_errors_indicator(live_errors);
                self.wired_service_errors_indicator(service_errors_row, now)
                    .on_press(
                        TerminalCommand::JOURNAL_PRESS_HINT,
                        JournalEventsInteraction::OpenLog(TerminalCommand::journal(
                            config,
                            live_service_errors(held_entries, now).follow_log_args(),
                        )),
                    )
                    .when_shown()
            },
            SERVICE_ERRORS_GLYPH.into(),
        )
    }

    fn coredump_log_rows<'view>(
        &'view self,
        config: &'view Config,
        now: SystemTime,
    ) -> Vec<GroupIndicator<'view>> {
        self.coredumps.indicator_rows(
            |held_entries| {
                self.wired_coredump_log_indicator(
                    config,
                    coredump_log_indicator(live_coredumps(held_entries, now)),
                    now,
                )
                .when_shown()
            },
            COREDUMP_LOG_GLYPH.into(),
        )
    }

    fn oom_kill_log_rows<'view>(
        &'view self,
        config: &'view Config,
        now: SystemTime,
    ) -> Vec<GroupIndicator<'view>> {
        self.oom_kills.indicator_rows(
            |held_entries| {
                self.wired_oom_kill_log_indicator(
                    config,
                    oom_kill_log_indicator(live_oom_kills(held_entries, now)),
                    now,
                )
                .when_shown()
            },
            OOM_KILL_LOG_GLYPH.into(),
        )
    }
}

impl JournalScopeGroup {
    fn icon(&self) -> IconGlyph {
        match self.unit_scope {
            SystemdUnitScope::SystemWide => Phosphor::Scroll(Weight::Regular).into(),
            SystemdUnitScope::UserSession => Phosphor::UserList(Weight::Regular).into(),
        }
    }
}
