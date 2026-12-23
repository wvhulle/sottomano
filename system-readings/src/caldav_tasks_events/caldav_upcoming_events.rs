use std::{
    collections::HashMap,
    mem,
    time::{Duration, Instant},
};

use chrono::{DateTime, Local};
use futures::{Stream, StreamExt, future::join_all, stream::FusedStream};

use super::caldav_agenda::{AgendaSnapshotPolling, account_change_triggers, online_account_gate};
use crate::{
    PushPolledSource, ReadCadence, Source,
    blocking_background_work::PreparedOnce,
    caldav_tasks_events::{
        caldav_agenda::{
            CaldavAccount, CalendarEntryQuery, CalendarHolding, CalendarHomePoller, Error,
        },
        caldav_calendar_discovery::{CalendarCollection, CalendarHome},
        caldav_event_query::{EventPhase, EventWindow, UpcomingEvent, query_upcoming_events},
        caldav_home_listing::SubscribedCalendar,
        caldav_server_provider::CaldavProvider,
        webcal_feed_expansion::download_feed_events,
    },
    source_loops::{FailureReread, push_poll_cadence, push_poll_loop},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpcomingEventList {
    pub push_recheck: Duration,
    pub events: Vec<UpcomingEvent>,
    pub calendar_count: usize,
    pub failed_subscription_names: Vec<String>,
    pub provider: CaldavProvider,
}

impl UpcomingEventList {
    #[must_use]
    pub fn next_event(&self, now: DateTime<Local>) -> Option<&UpcomingEvent> {
        self.events
            .iter()
            .find(|event| event.phase(now) != EventPhase::Ended)
    }
}

impl CalendarEntryQuery for UpcomingEvent {
    fn holding(calendar: &CalendarCollection) -> CalendarHolding {
        calendar.event_holding
    }

    async fn queried(
        home: &CalendarHome,
        calendar: &CalendarCollection,
        window: EventWindow,
    ) -> Result<Vec<Self>, Error> {
        query_upcoming_events(home, calendar, window).await
    }
}

struct FetchedSubscription {
    href: String,
    calendar_name: String,
    downloaded_at: Instant,
    window: EventWindow,
    feed_events: FeedEvents,
}

enum FeedEvents {
    Downloaded(Vec<UpcomingEvent>),
    KeptAfterFailedDownload(Vec<UpcomingEvent>),
}

impl FeedEvents {
    fn events(&self) -> &[UpcomingEvent] {
        match self {
            Self::Downloaded(events) | Self::KeptAfterFailedDownload(events) => events,
        }
    }

    fn into_events(self) -> Vec<UpcomingEvent> {
        match self {
            Self::Downloaded(events) | Self::KeptAfterFailedDownload(events) => events,
        }
    }
}

impl FetchedSubscription {
    async fn first_download(
        http_client: &reqwest::Client,
        subscription: &SubscribedCalendar,
        window: EventWindow,
    ) -> Self {
        Self {
            href: subscription.href.clone(),
            calendar_name: subscription.name.clone(),
            downloaded_at: Instant::now(),
            window,
            feed_events: downloaded_feed_events(http_client, subscription, window, Vec::new())
                .await,
        }
    }

    async fn redownloaded(
        self,
        http_client: &reqwest::Client,
        subscription: &SubscribedCalendar,
        window: EventWindow,
    ) -> Self {
        Self {
            calendar_name: subscription.name.clone(),
            downloaded_at: Instant::now(),
            window,
            feed_events: downloaded_feed_events(
                http_client,
                subscription,
                window,
                self.feed_events.into_events(),
            )
            .await,
            href: self.href,
        }
    }
}

async fn downloaded_feed_events(
    http_client: &reqwest::Client,
    subscription: &SubscribedCalendar,
    window: EventWindow,
    kept_events: Vec<UpcomingEvent>,
) -> FeedEvents {
    match download_feed_events(http_client, subscription, window).await {
        Ok(events) => FeedEvents::Downloaded(events),
        Err(error) => {
            tracing::warn!(name = %subscription.name, %error, "calendar subscription");
            FeedEvents::KeptAfterFailedDownload(kept_events)
        }
    }
}

pub struct UpcomingEventPoller {
    calendar_home: CalendarHomePoller<UpcomingEvent>,
    http_client: reqwest::Client,
    fetched_subscriptions: HashMap<String, FetchedSubscription>,
}

impl UpcomingEventPoller {
    async fn refresh_subscriptions(
        &mut self,
        subscriptions: &[SubscribedCalendar],
        window: EventWindow,
    ) {
        let mut previous_subscriptions = mem::take(&mut self.fetched_subscriptions);
        let http_client = &self.http_client;
        let refresh_interval = self.calendar_home.account.subscription_download_interval;
        let subscription_downloads = subscriptions.iter().map(|subscription| {
            let cached = previous_subscriptions.remove(&subscription.href);
            async move {
                match cached {
                    Some(cached)
                        if cached.window == window
                            && Instant::now()
                                .checked_duration_since(cached.downloaded_at)
                                .expect("a cached subscription was downloaded before now")
                                < refresh_interval =>
                    {
                        cached
                    }
                    Some(cached) => cached.redownloaded(http_client, subscription, window).await,
                    None => {
                        FetchedSubscription::first_download(http_client, subscription, window).await
                    }
                }
            }
        });
        join_all(subscription_downloads)
            .await
            .into_iter()
            .for_each(|fetched| {
                self.fetched_subscriptions
                    .insert(fetched.href.clone(), fetched);
            });
    }
}

impl AgendaSnapshotPolling for UpcomingEventPoller {
    type Snapshot = UpcomingEventList;

    async fn polled_snapshot(&mut self) -> Result<UpcomingEventList, Error> {
        let polled_home = self.calendar_home.poll().await?;
        self.refresh_subscriptions(
            &polled_home.listing.subscribed_calendars,
            polled_home.window,
        )
        .await;
        let now = Local::now();
        let mut events: Vec<UpcomingEvent> = self
            .calendar_home
            .fetched_entries()
            .chain(
                self.fetched_subscriptions
                    .values()
                    .flat_map(|subscription| subscription.feed_events.events()),
            )
            .filter(|event| event.phase(now) != EventPhase::Ended)
            .cloned()
            .collect();
        events.sort_by_key(|event| event.start.starts_at());
        let mut failed_subscription_names: Vec<String> = self
            .fetched_subscriptions
            .values()
            .filter(|subscription| {
                matches!(
                    subscription.feed_events,
                    FeedEvents::KeptAfterFailedDownload(_)
                )
            })
            .map(|subscription| subscription.calendar_name.clone())
            .collect();
        failed_subscription_names.sort();
        tracing::debug!(
            events = events.len(),
            calendars = self.calendar_home.fetched_calendars.len(),
            "upcoming events kept"
        );
        Ok(UpcomingEventList {
            push_recheck: self.calendar_home.account.push_safety_recheck_interval,
            events,
            failed_subscription_names,
            calendar_count: self.calendar_home.fetched_calendars.len()
                + self.fetched_subscriptions.len(),
            provider: polled_home.provider,
        })
    }
}

#[derive(Debug, Clone, Hash)]
pub struct UpcomingEventListSource {
    pub system_bus: SystemBus,
    pub caldav_account: CaldavAccount,
}

impl Source for UpcomingEventListSource {
    type Value = UpcomingEventList;
    type SourceError = Error;

    const NAME: &'static str = "Upcoming events";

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

impl PushPolledSource for UpcomingEventListSource {
    type PollState = PreparedOnce<UpcomingEventPoller>;

    fn change_triggers(
        &self,
    ) -> impl FusedStream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        account_change_triggers(&self.caldav_account).fuse()
    }

    async fn poll(
        &self,
        poller: &mut PreparedOnce<UpcomingEventPoller>,
    ) -> Result<UpcomingEventList, Self::SourceError> {
        poller
            .prepared_with(|| UpcomingEventPoller {
                calendar_home: CalendarHomePoller::new(self.caldav_account.clone()),
                http_client: reqwest::Client::new(),
                fetched_subscriptions: HashMap::new(),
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
pub struct CalendarAppLink {
    pub provider: CaldavProvider,
}

impl From<&UpcomingEventList> for CalendarAppLink {
    fn from(upcoming_events: &UpcomingEventList) -> Self {
        CalendarAppLink {
            provider: upcoming_events.provider.clone(),
        }
    }
}
