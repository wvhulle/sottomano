use std::time::Duration;

use chrono::{DateTime, Local};
use futures::{Stream, StreamExt, stream::FusedStream};

use super::caldav_agenda::{AgendaSnapshotPolling, account_change_triggers, online_account_gate};
use crate::{
    PushPolledSource, ReadCadence, Source,
    blocking_background_work::PreparedOnce,
    caldav_tasks_events::{
        caldav_agenda::{
            CaldavAccount, CalendarEntryQuery, CalendarHolding, CalendarHomePoller, Error,
        },
        caldav_calendar_discovery::{CalendarCollection, CalendarHome},
        caldav_event_query::EventWindow,
        caldav_server_provider::CaldavProvider,
        caldav_task_query::{OpenTask, TaskDueStatus, query_open_tasks},
    },
    source_loops::{FailureReread, push_poll_cadence, push_poll_loop},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenTaskList {
    pub push_recheck: Duration,
    pub tasks: Vec<OpenTask>,
    pub task_list_count: usize,
    pub provider: CaldavProvider,
}

impl OpenTaskList {
    #[must_use]
    pub fn overdue_task_count(&self, now: DateTime<Local>) -> usize {
        self.tasks
            .iter()
            .filter(|task| task.due_status(now) == TaskDueStatus::Overdue)
            .count()
    }
}

impl CalendarEntryQuery for OpenTask {
    fn holding(calendar: &CalendarCollection) -> CalendarHolding {
        calendar.task_holding
    }

    async fn queried(
        home: &CalendarHome,
        calendar: &CalendarCollection,
        _window: EventWindow,
    ) -> Result<Vec<Self>, Error> {
        query_open_tasks(home, calendar).await
    }
}

pub struct OpenTaskPoller {
    home_poller: CalendarHomePoller<OpenTask>,
}

impl AgendaSnapshotPolling for OpenTaskPoller {
    type Snapshot = OpenTaskList;

    async fn polled_snapshot(&mut self) -> Result<OpenTaskList, Error> {
        let polled_home = self.home_poller.poll().await?;
        let mut tasks: Vec<OpenTask> = self.home_poller.fetched_entries().cloned().collect();
        tasks.sort_by(OpenTask::earliest_due_first);
        Ok(OpenTaskList {
            push_recheck: self.home_poller.account.push_safety_recheck_interval,
            tasks,
            task_list_count: self.home_poller.fetched_calendars.len(),
            provider: polled_home.provider,
        })
    }
}

#[derive(Debug, Clone, Hash)]
pub struct OpenTaskListSource {
    pub system_bus: SystemBus,
    pub caldav_account: CaldavAccount,
}

impl Source for OpenTaskListSource {
    type Value = OpenTaskList;
    type SourceError = Error;

    const NAME: &'static str = "Open tasks";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        online_account_gate(&self.system_bus)
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        push_poll_loop(self)
    }

    fn read_cadence(value: &Self::Value) -> ReadCadence {
        push_poll_cadence::<Self>(value)
    }
}

impl PushPolledSource for OpenTaskListSource {
    type PollState = PreparedOnce<OpenTaskPoller>;

    fn change_triggers(
        &self,
    ) -> impl FusedStream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        account_change_triggers(&self.caldav_account).fuse()
    }

    async fn poll(
        &self,
        poller: &mut PreparedOnce<OpenTaskPoller>,
    ) -> Result<OpenTaskList, Self::SourceError> {
        poller
            .prepared_with(|| OpenTaskPoller {
                home_poller: CalendarHomePoller::new(self.caldav_account.clone()),
            })
            .polled_snapshot()
            .await
    }

    fn poll_period(value: &Self::Value) -> Duration {
        value.push_recheck
    }

    fn failure_reread(&self) -> FailureReread {
        FailureReread::AfterPeriod(self.caldav_account.push_safety_recheck_interval)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TasksAppLink {
    pub provider: CaldavProvider,
}

impl From<&OpenTaskList> for TasksAppLink {
    fn from(open_tasks: &OpenTaskList) -> Self {
        TasksAppLink {
            provider: open_tasks.provider.clone(),
        }
    }
}
