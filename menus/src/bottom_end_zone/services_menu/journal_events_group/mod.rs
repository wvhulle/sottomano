mod coredump_log;
mod journal_scope_group;
mod kernel_log;
mod oom_kill_log;
mod service_errors;

pub use journal_scope_group::{JournalScopeGroup, JournalScopeMessage};
use sottomano_system_readings::{
    SnapshotDelivery, SnapshotSource,
    systemd_units_journal::{
        SystemdUnitScope, journal_coredumps::CoredumpEntry, journal_oom_kills::OomKillEntry,
        journal_service_errors::ServiceErrorEntry,
    },
};
use sottomano_toml_config::severity::Severity;

use crate::group_indicators::node_tree::Presence;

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

pub(super) fn scoped_delivery<Snapshot>(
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

pub(super) fn coredumps_in_scope(
    coredumps: &[CoredumpEntry],
    unit_scope: SystemdUnitScope,
) -> Vec<CoredumpEntry> {
    coredumps
        .iter()
        .filter(|coredump| coredump.unit.unit_scope() == unit_scope)
        .cloned()
        .collect()
}

pub(super) fn service_errors_in_scope(
    service_errors: &[ServiceErrorEntry],
    unit_scope: SystemdUnitScope,
) -> Vec<ServiceErrorEntry> {
    service_errors
        .iter()
        .filter(|service_error| service_error.unit.unit_scope() == unit_scope)
        .cloned()
        .collect()
}

pub(super) fn oom_kills_in_scope(
    oom_kills: &[OomKillEntry],
    unit_scope: SystemdUnitScope,
) -> Vec<OomKillEntry> {
    oom_kills
        .iter()
        .filter(|oom_kill| oom_kill.unit.unit_scope() == unit_scope)
        .cloned()
        .collect()
}
