use iced::{Subscription, Task};
pub use journal_scope_group::JournalScopeGroup;

use crate::group_indicators::panel_node::{ErasedGroup, ErasedNode, Presence};

mod coredump_log;
mod journal_scope_group;
mod kernel_log;
mod oom_kill_log;
mod service_errors;

use sottomano_surfaces::background_runtime::{
    background_work::snapshot_subscription, clock::Clock, terminal_command::TerminalCommand,
};
use sottomano_system_readings::{
    SnapshotDelivery, SnapshotSource,
    systemd_units_journal::{
        SystemdUnitScope, journal_coredumps::CoredumpEntry,
        journal_kernel_errors::RepeatedKernelMessage, journal_oom_kills::OomKillEntry,
        journal_service_errors::ServiceErrorEntry,
    },
};
use sottomano_toml_config::severity::Severity;

use crate::group_indicators::subscribed_snapshot::SubscribedSnapshot;

pub const MESSAGE_CAP: usize = 100;

pub(super) fn shown_while_alerting(
    entry_severities: impl IntoIterator<Item = Severity>,
) -> Presence {
    if entry_severities
        .into_iter()
        .any(|entry_severity| entry_severity >= Severity::Warning)
    {
        Presence::Listed
    } else {
        Presence::Unlisted
    }
}

pub struct JournalEventsGroup {
    system_journal: JournalScopeGroup,
    user_journal: JournalScopeGroup,
}

impl Default for JournalEventsGroup {
    fn default() -> Self {
        Self {
            system_journal: JournalScopeGroup {
                unit_scope: SystemdUnitScope::SystemWide,
                kernel: SubscribedSnapshot::default(),
                service_errors: SubscribedSnapshot::default(),
                coredumps: SubscribedSnapshot::default(),
                oom_kills: SubscribedSnapshot::default(),
            },
            user_journal: JournalScopeGroup {
                unit_scope: SystemdUnitScope::UserSession,
                kernel: SubscribedSnapshot::default(),
                service_errors: SubscribedSnapshot::default(),
                coredumps: SubscribedSnapshot::default(),
                oom_kills: SubscribedSnapshot::default(),
            },
        }
    }
}

#[derive(Debug)]
pub enum JournalEventsMessage {
    Kernel(SnapshotDelivery<Vec<RepeatedKernelMessage>>),
    ServiceErrors(SnapshotDelivery<Vec<ServiceErrorEntry>>),
    Coredumps(SnapshotDelivery<Vec<CoredumpEntry>>),
    OomKills(SnapshotDelivery<Vec<OomKillEntry>>),
}

#[derive(Debug, Clone)]
pub enum JournalEventsInteraction {
    OpenLog(TerminalCommand),
}

fn scoped_delivery<Snapshot>(
    delivery: &SnapshotDelivery<Snapshot>,
    unit_scope: SystemdUnitScope,
    part_in_scope: impl Fn(&Snapshot, SystemdUnitScope) -> Snapshot,
) -> SnapshotDelivery<Snapshot>
where
    Snapshot: SnapshotSource,
    Snapshot::Error: Clone,
{
    match delivery {
        SnapshotDelivery::SourceUnavailable => SnapshotDelivery::SourceUnavailable,
        SnapshotDelivery::SnapshotDelivered {
            snapshot_fetch,
            delivery_cadence,
        } => SnapshotDelivery::SnapshotDelivered {
            snapshot_fetch: snapshot_fetch
                .as_ref()
                .map(|snapshot| part_in_scope(snapshot, unit_scope))
                .map_err(Clone::clone),
            delivery_cadence: *delivery_cadence,
        },
        SnapshotDelivery::SnapshotUnchanged => SnapshotDelivery::SnapshotUnchanged,
    }
}

fn coredumps_in_scope(
    coredumps: &[CoredumpEntry],
    unit_scope: SystemdUnitScope,
) -> Vec<CoredumpEntry> {
    coredumps
        .iter()
        .filter(|coredump| coredump.unit.unit_scope() == unit_scope)
        .cloned()
        .collect()
}

fn service_errors_in_scope(
    service_errors: &[ServiceErrorEntry],
    unit_scope: SystemdUnitScope,
) -> Vec<ServiceErrorEntry> {
    service_errors
        .iter()
        .filter(|service_error| service_error.unit.unit_scope() == unit_scope)
        .cloned()
        .collect()
}

fn oom_kills_in_scope(
    oom_kills: &[OomKillEntry],
    unit_scope: SystemdUnitScope,
) -> Vec<OomKillEntry> {
    oom_kills
        .iter()
        .filter(|oom_kill| oom_kill.unit.unit_scope() == unit_scope)
        .cloned()
        .collect()
}

impl JournalEventsGroup {
    pub fn subscription() -> Subscription<JournalEventsMessage> {
        Subscription::batch([
            snapshot_subscription::<Vec<RepeatedKernelMessage>>(())
                .map(JournalEventsMessage::Kernel),
            snapshot_subscription::<Vec<ServiceErrorEntry>>(())
                .map(JournalEventsMessage::ServiceErrors),
            snapshot_subscription::<Vec<CoredumpEntry>>(()).map(JournalEventsMessage::Coredumps),
            snapshot_subscription::<Vec<OomKillEntry>>(()).map(JournalEventsMessage::OomKills),
        ])
    }

    fn scope_groups_mut(&mut self) -> [&mut JournalScopeGroup; 2] {
        [&mut self.system_journal, &mut self.user_journal]
    }

    pub fn update(
        &mut self,
        journal_message: JournalEventsMessage,
        clock: Clock,
    ) -> Task<JournalEventsMessage> {
        match journal_message {
            JournalEventsMessage::Kernel(delivery) => {
                self.system_journal.kernel.receive(delivery, clock);
            }
            JournalEventsMessage::ServiceErrors(delivery) => {
                for scope_group in self.scope_groups_mut() {
                    scope_group.service_errors.receive(
                        scoped_delivery(
                            &delivery,
                            scope_group.unit_scope,
                            |service_errors, unit_scope| {
                                service_errors_in_scope(service_errors, unit_scope)
                            },
                        ),
                        clock,
                    );
                }
            }
            JournalEventsMessage::Coredumps(delivery) => {
                for scope_group in self.scope_groups_mut() {
                    scope_group.coredumps.receive(
                        scoped_delivery(
                            &delivery,
                            scope_group.unit_scope,
                            |coredumps, unit_scope| coredumps_in_scope(coredumps, unit_scope),
                        ),
                        clock,
                    );
                }
            }
            JournalEventsMessage::OomKills(delivery) => {
                for scope_group in self.scope_groups_mut() {
                    scope_group.oom_kills.receive(
                        scoped_delivery(
                            &delivery,
                            scope_group.unit_scope,
                            |oom_kills, unit_scope| oom_kills_in_scope(oom_kills, unit_scope),
                        ),
                        clock,
                    );
                }
            }
        }
        Task::none()
    }

    pub fn interact(interaction: JournalEventsInteraction) -> Task<JournalEventsMessage> {
        let JournalEventsInteraction::OpenLog(journal) = interaction;
        journal.open()
    }
}

impl JournalEventsGroup {
    #[must_use]
    pub fn group_nodes(&self) -> [ErasedNode<'_>; 2] {
        [
            ErasedGroup(&self.system_journal).into(),
            ErasedGroup(&self.user_journal).into(),
        ]
    }
}
