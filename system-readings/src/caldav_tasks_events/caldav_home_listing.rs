use std::{borrow::Cow, collections::HashSet};

use libdav::Depth;
use roxmltree::{Document, ExpandedName, Node};

use crate::caldav_tasks_events::{
    caldav_agenda::Error,
    caldav_calendar_discovery::{CalendarHome, last_path_segment},
    caldav_webdav_requests::{
        DAV_NAMESPACE, DavMethod, MultistatusRequest, dav_responses, response_href,
    },
};

const CALENDARSERVER_NAMESPACE: &str = "http://calendarserver.org/ns/";
const OWNCLOUD_NAMESPACE: &str = "http://owncloud.org/ns";
const HIDDEN_IN_NEXTCLOUD: &str = "0";
const LISTING_PROPFIND: &str =
    include_str!("caldav_request_bodies/nextcloud_home_listing_propfind.xml");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscribedCalendar {
    pub href: String,
    pub name: String,
    pub source_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarHomeListing {
    pub hidden_calendar_hrefs: HashSet<String>,
    pub subscribed_calendars: Vec<SubscribedCalendar>,
}

impl CalendarHomeListing {
    #[must_use]
    pub fn calendar_visibility(&self, calendar_href: &str) -> CalendarVisibility {
        if self.hidden_calendar_hrefs.contains(calendar_href) {
            CalendarVisibility::Hidden
        } else {
            CalendarVisibility::Shown
        }
    }
}

impl CalendarHome {
    pub async fn home_listing(&self) -> Result<CalendarHomeListing, Error> {
        self.multistatus_request(MultistatusRequest {
            method: DavMethod::Propfind,
            path: &self.path,
            depth: Depth::One,
            xml_body: LISTING_PROPFIND.to_owned(),
            parse_multistatus: parsed_home_listing,
        })
        .await
    }
}

pub fn parsed_home_listing(multistatus: &str) -> Result<CalendarHomeListing, roxmltree::Error> {
    let document = Document::parse(multistatus)?;
    let responses: Vec<Node> = dav_responses(&document).collect();
    Ok(CalendarHomeListing {
        hidden_calendar_hrefs: responses
            .iter()
            .copied()
            .filter(|response| nextcloud_visibility(*response) == CalendarVisibility::Hidden)
            .filter_map(response_href)
            .map(str::to_owned)
            .collect(),
        subscribed_calendars: responses
            .into_iter()
            .filter(|response| nextcloud_visibility(*response) == CalendarVisibility::Shown)
            .filter_map(subscribed_calendar)
            .collect(),
    })
}

fn subscribed_calendar(response: Node) -> Option<SubscribedCalendar> {
    if !response
        .descendants()
        .any(|node| node.tag_name() == ExpandedName::from((CALENDARSERVER_NAMESPACE, "subscribed")))
    {
        return None;
    }
    let href = response_href(response)?;
    let source = response
        .descendants()
        .find(|node| node.tag_name() == ExpandedName::from((CALENDARSERVER_NAMESPACE, "source")))?;
    let source_url = source
        .children()
        .find(|node| node.tag_name() == ExpandedName::from((DAV_NAMESPACE, "href")))?
        .text()?;
    let display_name = response
        .descendants()
        .find(|node| node.tag_name() == ExpandedName::from((DAV_NAMESPACE, "displayname")))
        .and_then(|node| node.text())
        .map(str::trim)
        .filter(|name| !name.is_empty());
    Some(SubscribedCalendar {
        href: href.to_owned(),
        name: display_name.map_or_else(|| last_path_segment(href), str::to_owned),
        source_url: fetchable_feed_url(source_url.trim()).into_owned(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarVisibility {
    Shown,
    Hidden,
}

fn nextcloud_visibility(response: Node) -> CalendarVisibility {
    if response
        .descendants()
        .find(|node| {
            node.tag_name() == ExpandedName::from((OWNCLOUD_NAMESPACE, "calendar-enabled"))
        })
        .and_then(|node| node.text())
        .is_some_and(|enabled| enabled.trim() == HIDDEN_IN_NEXTCLOUD)
    {
        CalendarVisibility::Hidden
    } else {
        CalendarVisibility::Shown
    }
}

fn fetchable_feed_url(source_url: &str) -> Cow<'_, str> {
    ["webcal://", "webcals://"]
        .into_iter()
        .find_map(|scheme| source_url.strip_prefix(scheme))
        .map_or(Cow::Borrowed(source_url), |rest| {
            Cow::Owned(format!("https://{rest}"))
        })
}
