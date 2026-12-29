use sottomano_bus_contract::notification_ids::{CloseReason, NotificationId};
use sottomano_system_ids::ProcessId;
use sottomano_system_readings::desktop_notifications::notification_data::Outbound;

use super::{ongoing_toast::OngoingKey, toast_updates::StoppedChangeWatch};
use crate::node_paths::IndicatorPath;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ToastId {
    Bus(NotificationId),
    Ongoing(OngoingKey),
    ChangeAnnouncement(IndicatorPath),
    CompositorFailure(String),
    ChangeWatchFailure(StoppedChangeWatch),
    ShellNotice(String),
    FinishedCommand {
        shell: ProcessId,
        command_line: String,
    },
}

pub(super) fn closed_signals(
    closed: impl IntoIterator<Item = ToastId>,
    reason: CloseReason,
) -> Vec<Outbound> {
    closed
        .into_iter()
        .filter_map(|id| match id {
            ToastId::Bus(id) => Some(Outbound::Closed { id, reason }),
            ToastId::Ongoing(_)
            | ToastId::ChangeAnnouncement(_)
            | ToastId::CompositorFailure(_)
            | ToastId::ChangeWatchFailure(_)
            | ToastId::ShellNotice(_)
            | ToastId::FinishedCommand { .. } => None,
        })
        .collect()
}
