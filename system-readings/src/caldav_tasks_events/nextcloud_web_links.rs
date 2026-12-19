use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::NaiveTime;
use reqwest::Url;
use url::form_urlencoded::byte_serialize;

use crate::caldav_tasks_events::{
    agenda_moment_zones::AgendaMoment,
    caldav_event_query::{EventOrigin, UpcomingEvent},
    caldav_task_query::OpenTask,
};

const NEXTCLOUD_DAV_PATH: &str = "/remote.php/dav/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextcloudWebRoot {
    root: String,
}

impl NextcloudWebRoot {
    #[must_use]
    pub fn detected(server_url: &str, calendar_href: &str) -> Option<Self> {
        let (install_path, _) = calendar_href.split_once(NEXTCLOUD_DAV_PATH)?;
        let origin = Url::parse(server_url)
            .inspect_err(|parse_failure| {
                tracing::debug!(%server_url, error = %parse_failure, "caldav: server url is malformed");
            })
            .ok()?
            .origin()
            .ascii_serialization();
        Some(Self {
            root: format!("{origin}{install_path}"),
        })
    }

    #[must_use]
    pub fn calendar_app(&self) -> String {
        format!("{}/apps/calendar", self.root)
    }

    #[must_use]
    pub fn tasks_app(&self) -> String {
        format!("{}/apps/tasks", self.root)
    }

    #[must_use]
    pub fn event_details(&self, event: &UpcomingEvent) -> Option<String> {
        let EventOrigin::CalendarObject {
            object_href,
            recurrence_id,
        } = &event.origin
        else {
            return None;
        };
        let object_id: String = byte_serialize(STANDARD.encode(object_href).as_bytes()).collect();
        Some(format!(
            "{}/edit/{object_id}/{}",
            self.calendar_app(),
            calendar_js_unix_seconds(*recurrence_id)
        ))
    }

    #[must_use]
    pub fn task_details(&self, task: &OpenTask) -> Option<String> {
        let mut segments = task
            .object_href
            .rsplit('/')
            .filter(|segment| !segment.is_empty());
        let task_file = segments.next()?;
        let calendar_uri = segments.next()?;
        Some(format!(
            "{}/calendars/{calendar_uri}/tasks/{task_file}",
            self.tasks_app()
        ))
    }
}

fn calendar_js_unix_seconds(recurrence_id: AgendaMoment) -> i64 {
    match recurrence_id {
        AgendaMoment::AllDay(day) => day.and_time(NaiveTime::MIN).and_utc().timestamp(),
        AgendaMoment::Floating(wall_clock) => wall_clock.and_utc().timestamp(),
        AgendaMoment::Zoned(instant) => instant.timestamp(),
    }
}
