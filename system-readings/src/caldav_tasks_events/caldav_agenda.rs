use std::{
    collections::HashMap,
    mem,
    path::PathBuf,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use calcard::icalendar::ICalendar;
use chrono::Local;
use futures::{Stream, future::try_join_all};
use http::uri::InvalidUri;
use libdav::ServiceForUrlError;

use crate::{
    SnapshotFetch, SnapshotSource, SourcePresence, StateChange,
    caldav_tasks_events::{
        caldav_calendar_discovery::{
            CaldavLogin, CalendarCollection, CalendarHome, ChangeTracking, connect_calendar_home,
        },
        caldav_event_query::EventWindow,
        caldav_home_listing::{CalendarHomeListing, CalendarVisibility},
        caldav_request_failures::CaldavRequestFailure,
        caldav_server_provider::CaldavProvider,
        caldav_webdav_requests::{CaldavRequestError, CalendarObjectData},
        nextcloud_notify_push::{NotifyPushFailure, PushLogin, activity_pings},
    },
    delivery_cadence_drivers::{
        CarriedRead, PeriodicPolling, SamplingNeed, triggered_deliveries_with_recheck,
    },
    network_connectivity::internet_connectivity_gate,
    secret_file_reads::{SecretUnreadable, read_secret},
    system_protocol_clients::dbus_desktop_buses::{OnBus, SystemBus},
};

#[derive(Debug, Clone, thiserror::Error)]
pub enum Error {
    #[error("password: {0}")]
    Secret(#[from] SecretUnreadable),
    #[error("user or password rejected (HTTP 401)")]
    Rejected,
    #[error("server names no current-user-principal")]
    NoCurrentUserPrincipal,
    #[error("principal has no calendar-home-set")]
    NoCalendarHomeSet,
    #[error("upcoming_days reaches past the calendar")]
    WindowBeyondCalendar,
    #[error("caldav request: {0}")]
    Dav(CaldavRequestFailure),
    #[error("server url unparseable")]
    ServerUrlUnparseable,
    #[error("server url scheme: missing scheme in URL")]
    ServerUrlSchemeMissing,
    #[error("server url scheme: unknown scheme in URL")]
    ServerUrlSchemeUnknown,
    #[error("server url names no host")]
    ServerUrlWithoutHost,
    #[error("caldav context path: {0}")]
    ContextPathUnresolved(CaldavRequestFailure),
    #[error("current-user-principal lookup: {0}")]
    PrincipalLookup(CaldavRequestFailure),
    #[error("caldav request timed out")]
    TimedOut,
    #[error("nextcloud push: {0}")]
    NotifyPush(#[from] NotifyPushFailure),
}

impl From<CaldavRequestError> for Error {
    fn from(request_failure: CaldavRequestError) -> Self {
        match request_failure {
            CaldavRequestError::BadStatusCode(status) if status.as_u16() == 401 => Error::Rejected,
            other => Error::Dav(CaldavRequestFailure::from(other)),
        }
    }
}

impl From<InvalidUri> for Error {
    fn from(_: InvalidUri) -> Self {
        Error::ServerUrlUnparseable
    }
}

impl From<ServiceForUrlError> for Error {
    fn from(scheme_error: ServiceForUrlError) -> Self {
        match scheme_error {
            ServiceForUrlError::MissingScheme => Error::ServerUrlSchemeMissing,
            ServiceForUrlError::UnknownScheme => Error::ServerUrlSchemeUnknown,
        }
    }
}

pub(super) struct CalendarResource {
    pub href: String,
    pub calendar: ICalendar,
}

pub(super) fn parsed_calendar_data(objects: Vec<CalendarObjectData>) -> Vec<CalendarResource> {
    objects
        .into_iter()
        .filter_map(|object| {
            let Ok(calendar) = ICalendar::parse(&object.calendar_data) else {
                tracing::warn!("calendar object {}: data is not iCalendar", object.href);
                return None;
            };
            Some(CalendarResource {
                calendar,
                href: object.href,
            })
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CaldavAccount {
    pub server_url: String,
    pub user: String,
    pub password: PathBuf,
    pub upcoming_days: u32,
    pub change_poll_interval: Duration,
    pub push_safety_recheck_interval: Duration,
    pub subscription_download_interval: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarHolding {
    Holds,
    Lacks,
}

pub(super) trait CalendarEntryQuery: Clone + Send + Sync + 'static {
    fn holding(calendar: &CalendarCollection) -> CalendarHolding;

    fn queried(
        home: &CalendarHome,
        calendar: &CalendarCollection,
        window: EventWindow,
    ) -> impl Future<Output = Result<Vec<Self>, Error>> + Send;
}

pub(super) trait AgendaSnapshotPolling: Send + 'static {
    type Snapshot: SnapshotSource<Error = Error> + PartialEq;

    fn polled_snapshot(&mut self) -> impl Future<Output = Result<Self::Snapshot, Error>> + Send;
}

pub(super) fn push_or_poll_deliveries<Poller: AgendaSnapshotPolling>(
    OnBus {
        bus: system_bus,
        inputs: account,
    }: OnBus<SystemBus, CaldavAccount>,
    new_poller: impl Fn(CaldavAccount) -> Poller + Send + 'static,
) -> impl Stream<Item = SnapshotFetch<Poller::Snapshot>> + Send {
    internet_connectivity_gate::while_online(system_bus, move || {
        push_or_poll_session(&account, new_poller(account.clone()))
    })
}

fn push_or_poll_session<Poller: AgendaSnapshotPolling>(
    account: &CaldavAccount,
    poller: Poller,
) -> impl Stream<Item = SnapshotFetch<Poller::Snapshot>> + Send + use<Poller> {
    let push_live = Arc::new(AtomicBool::new(false));
    let push_login = PushLogin {
        server_url: account.server_url.clone(),
        user: account.user.clone(),
        password: account.password.clone(),
    };
    let recheck = PeriodicPolling::every(account.push_safety_recheck_interval);
    triggered_deliveries_with_recheck(
        activity_pings(push_login, push_live),
        account.change_poll_interval,
        recheck,
        poller,
        |mut poller| async move {
            let snapshot_fetch = poller.polled_snapshot().await;
            CarriedRead {
                carried_state: poller,
                snapshot_fetch,
            }
        },
        |_| SamplingNeed::KeepSampling,
    )
}

enum HomeConnection {
    Disconnected,
    Connected {
        home: Box<CalendarHome>,
        password: String,
    },
}

pub(super) struct FetchedCalendar<Entry> {
    href: String,
    change_tracking: ChangeTracking,
    window: EventWindow,
    entries: Vec<Entry>,
}

impl<Entry: CalendarEntryQuery> FetchedCalendar<Entry> {
    async fn fetch(
        home: &CalendarHome,
        calendar: &CalendarCollection,
        window: EventWindow,
    ) -> Result<Self, Error> {
        Ok(Self {
            href: calendar.href.clone(),
            change_tracking: calendar.change_tracking.clone(),
            window,
            entries: Entry::queried(home, calendar, window).await?,
        })
    }
}

pub(super) struct PolledCalendarHome {
    pub listing: CalendarHomeListing,
    pub provider: CaldavProvider,
    pub window: EventWindow,
}

pub(super) struct CalendarHomePoller<Entry> {
    pub(super) account: CaldavAccount,
    connection: HomeConnection,
    pub(super) fetched_calendars: HashMap<String, FetchedCalendar<Entry>>,
}

impl<Entry: CalendarEntryQuery> CalendarHomePoller<Entry> {
    pub(super) fn new(account: CaldavAccount) -> Self {
        Self {
            account,
            connection: HomeConnection::Disconnected,
            fetched_calendars: HashMap::new(),
        }
    }

    pub(super) fn fetched_entries(&self) -> impl Iterator<Item = &Entry> {
        self.fetched_calendars
            .values()
            .flat_map(|calendar| calendar.entries.iter())
    }

    pub(super) async fn poll(&mut self) -> Result<PolledCalendarHome, Error> {
        let password = read_secret(&self.account.password)?;
        let home = self.connected_home(password).await?;
        let refreshed = self.refresh(&home).await;
        if refreshed.is_err() {
            self.connection = HomeConnection::Disconnected;
        }
        refreshed
    }

    async fn connected_home(&mut self, password: String) -> Result<CalendarHome, Error> {
        if let HomeConnection::Connected {
            home,
            password: known_password,
        } = &self.connection
            && *known_password == password
        {
            return Ok(CalendarHome::clone(home));
        }
        let home = connect_calendar_home(CaldavLogin {
            server_url: &self.account.server_url,
            user: &self.account.user,
            password: &password,
        })
        .await?;
        self.connection = HomeConnection::Connected {
            home: Box::new(home.clone()),
            password,
        };
        Ok(home)
    }

    async fn refresh(&mut self, home: &CalendarHome) -> Result<PolledCalendarHome, Error> {
        let listing = home.home_listing().await?;
        let calendars = home.list_calendars().await?;
        let window = EventWindow {
            first_day: Local::now().date_naive(),
            days: self.account.upcoming_days,
        };
        let shown_calendars: Vec<&CalendarCollection> = calendars
            .iter()
            .filter(|calendar| {
                listing.calendar_visibility(&calendar.href) == CalendarVisibility::Shown
            })
            .collect();
        let provider = CaldavProvider::detected(
            &self.account.server_url,
            shown_calendars
                .iter()
                .map(|calendar| calendar.href.as_str()),
        );
        let mut previous_calendars = mem::take(&mut self.fetched_calendars);
        let calendar_fetches = shown_calendars
            .into_iter()
            .filter(|calendar| Entry::holding(calendar) == CalendarHolding::Holds)
            .map(|calendar| {
                let cached = previous_calendars.remove(&calendar.href);
                async move {
                    match cached {
                        Some(cached)
                            if cached.window == window
                                && calendar
                                    .change_tracking
                                    .change_since(&cached.change_tracking)
                                    == StateChange::Unchanged =>
                        {
                            Ok(cached)
                        }
                        _ => FetchedCalendar::fetch(home, calendar, window).await,
                    }
                }
            });
        try_join_all(calendar_fetches)
            .await?
            .into_iter()
            .for_each(|fetched| {
                self.fetched_calendars.insert(fetched.href.clone(), fetched);
            });
        Ok(PolledCalendarHome {
            listing,
            provider,
            window,
        })
    }
}

impl From<Error> for SourcePresence {
    fn from(_failure: Error) -> Self {
        SourcePresence::Present
    }
}
