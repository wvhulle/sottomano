use std::collections::HashMap;

use procfs::{ProcError, process::Process};
pub use sottomano_ctl::browser_page_reports::{BrowsingPrivacy, TabSound};
use sottomano_ctl::{
    browser_page_reports::{BrowserProcessId, BrowserTabId, BrowserWindowId, OpenBrowserPage},
    browser_window_marker::MarkedTitle,
};

use super::page_details::{DeviceCaptures, PageAddress, PageDownloads, PageLoad};
use crate::split_app_title::title_without_brand;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageSite {
    Hosted(String),
    Hostless,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageFavicon {
    Linked(String),
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageContainer {
    Default,
    Named(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportedBrowserPage {
    pub browser_pid: BrowserProcessId,
    pub tab_id: BrowserTabId,
    pub window_id: BrowserWindowId,
    pub window_title: String,
    pub site: PageSite,
    pub favicon: PageFavicon,
    pub sound: TabSound,
    pub container: PageContainer,
    pub privacy: BrowsingPrivacy,
    pub address: PageAddress,
    pub captures: DeviceCaptures,
    pub load_state: PageLoad,
    pub downloads: PageDownloads,
}

impl ReportedBrowserPage {
    fn from_open_page(browser_pid: BrowserProcessId, open_page: OpenBrowserPage) -> Self {
        let captures = DeviceCaptures::from(open_page.captures);
        let downloads = PageDownloads::from(open_page.downloads);
        Self {
            captures,
            downloads,
            address: if open_page.url.is_empty() {
                PageAddress::Missing
            } else {
                PageAddress::Linked(open_page.url)
            },
            load_state: open_page.load,
            browser_pid,
            tab_id: open_page.tab_id,
            window_id: open_page.window_id,
            window_title: open_page.window_title,
            site: if open_page.host.is_empty() {
                PageSite::Hostless
            } else {
                PageSite::Hosted(open_page.host)
            },
            favicon: if open_page.favicon_url.is_empty() {
                PageFavicon::Missing
            } else {
                PageFavicon::Linked(open_page.favicon_url)
            },
            sound: open_page.sound,
            container: if open_page.container_name.is_empty() {
                PageContainer::Default
            } else {
                PageContainer::Named(open_page.container_name)
            },
            privacy: open_page.privacy,
        }
    }

    #[must_use]
    pub fn favicon_url(&self) -> Option<&str> {
        match &self.favicon {
            PageFavicon::Linked(favicon_url) => Some(favicon_url),
            PageFavicon::Missing => None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct BrowserPageReports {
    pub by_browser: HashMap<BrowserProcessId, Vec<ReportedBrowserPage>>,
}

impl BrowserPageReports {
    pub fn record(&mut self, browser_pid: BrowserProcessId, open_pages: Vec<OpenBrowserPage>) {
        self.by_browser.insert(
            browser_pid,
            open_pages
                .into_iter()
                .map(|open_page| ReportedBrowserPage::from_open_page(browser_pid, open_page))
                .collect(),
        );
    }

    pub fn forget_exited_browsers(&mut self) {
        self.by_browser
            .retain(|browser_pid, _| match Process::new(browser_pid.0) {
                Ok(_) => true,
                Err(ProcError::NotFound(_)) => false,
                Err(lookup_failure) => {
                    tracing::debug!(browser_pid = browser_pid.0, error = %lookup_failure, "reporting browser is unreadable");
                    true
                }
            });
    }

    #[must_use]
    pub fn shown_in_window(
        &self,
        browser_pid: BrowserProcessId,
        title_brands: &[&str],
        marked_title: MarkedTitle<'_>,
    ) -> Option<&ReportedBrowserPage> {
        let reported_pages = self.by_browser.get(&browser_pid)?;
        let window_title = match marked_title {
            MarkedTitle::Marked { browser_window, .. } => {
                return reported_pages
                    .iter()
                    .find(|page| page.window_id == browser_window);
            }
            MarkedTitle::Unmarked { title } => title,
        };
        let Some(page_title) = title_without_brand(window_title, title_brands) else {
            tracing::debug!(
                browser_pid = browser_pid.0,
                window_title,
                ?title_brands,
                "browser window title carries none of its edition's brands"
            );
            return None;
        };
        let matching_pages: Vec<&ReportedBrowserPage> = reported_pages
            .iter()
            .filter(|page| page.window_title == page_title)
            .collect();
        let [matched_page] = matching_pages.as_slice() else {
            let reported_titles: Vec<&str> = reported_pages
                .iter()
                .map(|page| page.window_title.as_str())
                .collect();
            tracing::debug!(
                browser_pid = browser_pid.0,
                page_title,
                matching_pages = matching_pages.len(),
                ?reported_titles,
                "browser window matches no single reported page"
            );
            return None;
        };
        Some(matched_page)
    }
}

#[cfg(test)]
mod tests {
    use sottomano_ctl::{
        browser_page_reports::{PageLoad, ReportedCaptures, ReportedDownloads},
        browser_window_marker::window_marker,
    };

    use super::*;
    use crate::browser::firefox::{
        developer_edition::DEVELOPER_EDITION_TITLE_BRANDS, release::RELEASE_TITLE_BRANDS,
    };

    fn open_page(tab_id: i32, window_title: &str, host: &str) -> OpenBrowserPage {
        OpenBrowserPage {
            tab_id: BrowserTabId(tab_id),
            window_id: BrowserWindowId(tab_id),
            window_title: window_title.to_owned(),
            host: host.to_owned(),
            url: format!("https://{host}/"),
            favicon_url: String::new(),
            sound: TabSound::Silent,
            container_name: String::new(),
            privacy: BrowsingPrivacy::Regular,
            captures: ReportedCaptures::default(),
            load: PageLoad::Loaded,
            downloads: ReportedDownloads::default(),
        }
    }

    #[test]
    fn window_matches_the_page_with_its_title() {
        let mut page_reports = BrowserPageReports::default();
        page_reports.record(
            BrowserProcessId(40),
            vec![
                open_page(1, "Issues", "github.com"),
                open_page(2, "Inbox", "mail.example.com"),
            ],
        );
        let matched_page = page_reports
            .shown_in_window(
                BrowserProcessId(40),
                &RELEASE_TITLE_BRANDS,
                MarkedTitle::from("Issues — Mozilla Firefox"),
            )
            .unwrap();
        assert_eq!(matched_page.site, PageSite::Hosted("github.com".to_owned()));
    }

    #[test]
    fn a_marked_window_matches_its_page_even_when_titles_repeat() {
        let mut page_reports = BrowserPageReports::default();
        page_reports.record(
            BrowserProcessId(40),
            vec![
                open_page(1, "New Tab", "github.com"),
                open_page(2, "New Tab", "mail.example.com"),
            ],
        );
        let matched_page = page_reports
            .shown_in_window(
                BrowserProcessId(40),
                &RELEASE_TITLE_BRANDS,
                MarkedTitle::from(
                    format!(
                        "{}New Tab — Mozilla Firefox",
                        window_marker(BrowserWindowId(2))
                    )
                    .as_str(),
                ),
            )
            .unwrap();
        assert_eq!(matched_page.tab_id, BrowserTabId(2));
    }

    #[test]
    fn window_of_another_browser_matches_nothing() {
        let mut page_reports = BrowserPageReports::default();
        page_reports.record(
            BrowserProcessId(40),
            vec![open_page(1, "Issues", "github.com")],
        );
        assert_eq!(
            page_reports.shown_in_window(
                BrowserProcessId(41),
                &RELEASE_TITLE_BRANDS,
                MarkedTitle::from("Issues — Mozilla Firefox"),
            ),
            None
        );
    }

    #[test]
    fn unreported_title_matches_nothing() {
        let mut page_reports = BrowserPageReports::default();
        page_reports.record(
            BrowserProcessId(40),
            vec![open_page(1, "Issues", "github.com")],
        );
        assert_eq!(
            page_reports.shown_in_window(
                BrowserProcessId(40),
                &RELEASE_TITLE_BRANDS,
                MarkedTitle::from("Pulls — Mozilla Firefox"),
            ),
            None
        );
    }

    #[test]
    fn duplicate_titles_match_nothing() {
        let mut page_reports = BrowserPageReports::default();
        page_reports.record(
            BrowserProcessId(40),
            vec![
                open_page(1, "Home", "github.com"),
                open_page(2, "Home", "gitlab.com"),
            ],
        );
        assert_eq!(
            page_reports.shown_in_window(
                BrowserProcessId(40),
                &RELEASE_TITLE_BRANDS,
                MarkedTitle::from("Home — Mozilla Firefox"),
            ),
            None
        );
    }

    #[test]
    fn private_window_title_matches_its_page() {
        let mut page_reports = BrowserPageReports::default();
        page_reports.record(
            BrowserProcessId(40),
            vec![open_page(1, "Issues", "github.com")],
        );
        assert!(
            page_reports
                .shown_in_window(
                    BrowserProcessId(40),
                    &RELEASE_TITLE_BRANDS,
                    MarkedTitle::from("Issues — Mozilla Firefox Private Browsing"),
                )
                .is_some()
        );
    }

    #[test]
    fn developer_edition_window_title_matches_its_page() {
        let mut page_reports = BrowserPageReports::default();
        page_reports.record(
            BrowserProcessId(40),
            vec![open_page(1, "Issues", "github.com")],
        );
        assert!(
            page_reports
                .shown_in_window(
                    BrowserProcessId(40),
                    &DEVELOPER_EDITION_TITLE_BRANDS,
                    MarkedTitle::from("Issues — Firefox Developer Edition"),
                )
                .is_some()
        );
    }

    #[test]
    fn developer_edition_title_matches_nothing_under_release_brands() {
        let mut page_reports = BrowserPageReports::default();
        page_reports.record(
            BrowserProcessId(40),
            vec![open_page(1, "Issues", "github.com")],
        );
        assert_eq!(
            page_reports.shown_in_window(
                BrowserProcessId(40),
                &RELEASE_TITLE_BRANDS,
                MarkedTitle::from("Issues — Firefox Developer Edition"),
            ),
            None
        );
    }
}
