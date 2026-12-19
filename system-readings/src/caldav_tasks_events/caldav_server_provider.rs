use reqwest::Url;

use crate::caldav_tasks_events::nextcloud_web_links::NextcloudWebRoot;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaldavProvider {
    Nextcloud(NextcloudWebRoot),
    Icloud,
    GoogleCalendar,
    Zoho,
    MailboxOrg,
    Unrecognised,
}

const HOSTED_PROVIDER_DOMAINS: [(&str, CaldavProvider); 6] = [
    ("icloud.com", CaldavProvider::Icloud),
    ("google.com", CaldavProvider::GoogleCalendar),
    ("googleusercontent.com", CaldavProvider::GoogleCalendar),
    ("zoho.com", CaldavProvider::Zoho),
    ("zoho.eu", CaldavProvider::Zoho),
    ("mailbox.org", CaldavProvider::MailboxOrg),
];

impl CaldavProvider {
    #[must_use]
    pub fn detected<'hrefs>(
        server_url: &str,
        calendar_hrefs: impl IntoIterator<Item = &'hrefs str>,
    ) -> Self {
        calendar_hrefs
            .into_iter()
            .find_map(|calendar_href| NextcloudWebRoot::detected(server_url, calendar_href))
            .map(CaldavProvider::Nextcloud)
            .or_else(|| hosted_provider(server_url))
            .unwrap_or(CaldavProvider::Unrecognised)
    }

    #[must_use]
    pub fn nextcloud_web_root(&self) -> Option<&NextcloudWebRoot> {
        match self {
            CaldavProvider::Nextcloud(web_root) => Some(web_root),
            _ => None,
        }
    }
}

fn hosted_provider(server_url: &str) -> Option<CaldavProvider> {
    let url = Url::parse(server_url)
        .inspect_err(|parse_failure| {
            tracing::warn!(%server_url, error = %parse_failure, "caldav: server url is malformed");
        })
        .ok()?;
    let host = url.host_str()?;
    HOSTED_PROVIDER_DOMAINS
        .into_iter()
        .find(|(domain, _)| host == *domain || host.ends_with(&format!(".{domain}")))
        .map(|(_, provider)| provider)
}
