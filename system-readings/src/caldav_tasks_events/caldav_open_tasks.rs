use chrono::{DateTime, Local};
use futures::Stream;

use crate::{
    DerivedSource, SnapshotFetch, SnapshotSource,
    caldav_tasks_events::{
        caldav_agenda::{
            AgendaSnapshotPolling, CaldavAccount, CalendarEntryQuery, CalendarHolding,
            CalendarHomePoller, Error, push_or_poll_deliveries,
        },
        caldav_calendar_discovery::{CalendarCollection, CalendarHome},
        caldav_event_query::EventWindow,
        caldav_server_provider::CaldavProvider,
        caldav_task_query::{OpenTask, TaskDueStatus, query_open_tasks},
    },
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    system_protocol_clients::dbus_desktop_buses::{OnBus, SystemBus},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenTaskList {
    pub push_recheck: PeriodicPolling,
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

struct OpenTaskPoller {
    home_poller: CalendarHomePoller<OpenTask>,
}

impl AgendaSnapshotPolling for OpenTaskPoller {
    type Snapshot = OpenTaskList;

    async fn polled_snapshot(&mut self) -> Result<OpenTaskList, Error> {
        let polled_home = self.home_poller.poll().await?;
        let mut tasks: Vec<OpenTask> = self.home_poller.fetched_entries().cloned().collect();
        tasks.sort_by(OpenTask::earliest_due_first);
        Ok(OpenTaskList {
            push_recheck: PeriodicPolling::every(
                self.home_poller.account.push_safety_recheck_interval,
            ),
            tasks,
            task_list_count: self.home_poller.fetched_calendars.len(),
            provider: polled_home.provider,
        })
    }
}

impl SnapshotSource for OpenTaskList {
    type Error = Error;
    type StreamInputs = OnBus<SystemBus, CaldavAccount>;

    const NAME: &'static str = "Open tasks";

    fn snapshot_stream(
        account: Self::StreamInputs,
    ) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        push_or_poll_deliveries(account, |account| OpenTaskPoller {
            home_poller: CalendarHomePoller::new(account),
        })
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::LivePushWithRecheck(self.push_recheck)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TasksAppLink {
    pub provider: CaldavProvider,
}

impl DerivedSource for TasksAppLink {
    type Base = OpenTaskList;

    const NAME: &'static str = "Tasks app";

    fn derive(open_tasks: &OpenTaskList) -> Self {
        TasksAppLink {
            provider: open_tasks.provider.clone(),
        }
    }
}
