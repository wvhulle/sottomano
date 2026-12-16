use std::collections::HashMap;

use procfs::{ProcError, process::Process};
use sottomano_ctl::browser_page_reports::OpenBrowserPage;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabSound {
    Silent,
    Audible,
    Muted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageContainer {
    Default,
    Named(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowsingPrivacy {
    Regular,
    Private,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportedBrowserPage {
    pub browser_pid: i32,
    pub tab_id: i32,
    pub window_title: String,
    pub site: PageSite,
    pub favicon: PageFavicon,
    pub sound: TabSound,
    pub container: PageContainer,
    pub privacy: BrowsingPrivacy,
}

impl ReportedBrowserPage {
    fn from_open_page(browser_pid: i32, open_page: OpenBrowserPage) -> Self {
        Self {
            browser_pid,
            tab_id: open_page.tab_id,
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
            sound: if open_page.muted {
                TabSound::Muted
            } else if open_page.audible {
                TabSound::Audible
            } else {
                TabSound::Silent
            },
            container: if open_page.container_name.is_empty() {
                PageContainer::Default
            } else {
                PageContainer::Named(open_page.container_name)
            },
            privacy: if open_page.private {
                BrowsingPrivacy::Private
            } else {
                BrowsingPrivacy::Regular
            },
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
    pub by_browser: HashMap<i32, Vec<ReportedBrowserPage>>,
}

impl BrowserPageReports {
    pub fn record(&mut self, browser_pid: i32, open_pages: Vec<OpenBrowserPage>) {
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
            .retain(|&browser_pid, _| match Process::new(browser_pid) {
                Ok(_) => true,
                Err(ProcError::NotFound(_)) => false,
                Err(lookup_failure) => {
                    tracing::debug!(browser_pid, error = %lookup_failure, "reporting browser is unreadable");
                    true
                }
            });
    }

    #[must_use]
    pub fn shown_in_window(
        &self,
        browser_pid: i32,
        title_brands: &[&str],
        window_title: &str,
    ) -> Option<&ReportedBrowserPage> {
        let reported_pages = self.by_browser.get(&browser_pid)?;
        let Some(page_title) = title_without_brand(window_title, title_brands) else {
            tracing::debug!(
                browser_pid,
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
                browser_pid,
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
    use super::*;
    use crate::browser::firefox::{
        developer_edition::DEVELOPER_EDITION_TITLE_BRANDS, release::RELEASE_TITLE_BRANDS,
    };

    fn open_page(tab_id: i32, window_title: &str, host: &str) -> OpenBrowserPage {
        OpenBrowserPage {
            tab_id,
            window_title: window_title.to_owned(),
            host: host.to_owned(),
            favicon_url: String::new(),
            audible: false,
            muted: false,
            container_name: String::new(),
            private: false,
        }
    }

    #[test]
    fn window_matches_the_page_with_its_title() {
        let mut page_reports = BrowserPageReports::default();
        page_reports.record(
            40,
            vec![
                open_page(1, "Issues", "github.com"),
                open_page(2, "Inbox", "mail.example.com"),
            ],
        );
        let matched_page = page_reports
            .shown_in_window(40, &RELEASE_TITLE_BRANDS, "Issues — Mozilla Firefox")
            .unwrap();
        assert_eq!(matched_page.site, PageSite::Hosted("github.com".to_owned()));
    }

    #[test]
    fn window_of_another_browser_matches_nothing() {
        let mut page_reports = BrowserPageReports::default();
        page_reports.record(40, vec![open_page(1, "Issues", "github.com")]);
        assert_eq!(
            page_reports.shown_in_window(41, &RELEASE_TITLE_BRANDS, "Issues — Mozilla Firefox"),
            None
        );
    }

    #[test]
    fn unreported_title_matches_nothing() {
        let mut page_reports = BrowserPageReports::default();
        page_reports.record(40, vec![open_page(1, "Issues", "github.com")]);
        assert_eq!(
            page_reports.shown_in_window(40, &RELEASE_TITLE_BRANDS, "Pulls — Mozilla Firefox"),
            None
        );
    }

    #[test]
    fn duplicate_titles_match_nothing() {
        let mut page_reports = BrowserPageReports::default();
        page_reports.record(
            40,
            vec![
                open_page(1, "Home", "github.com"),
                open_page(2, "Home", "gitlab.com"),
            ],
        );
        assert_eq!(
            page_reports.shown_in_window(40, &RELEASE_TITLE_BRANDS, "Home — Mozilla Firefox"),
            None
        );
    }

    #[test]
    fn private_window_title_matches_its_page() {
        let mut page_reports = BrowserPageReports::default();
        page_reports.record(40, vec![open_page(1, "Issues", "github.com")]);
        assert!(
            page_reports
                .shown_in_window(
                    40,
                    &RELEASE_TITLE_BRANDS,
                    "Issues — Mozilla Firefox Private Browsing"
                )
                .is_some()
        );
    }

    #[test]
    fn developer_edition_window_title_matches_its_page() {
        let mut page_reports = BrowserPageReports::default();
        page_reports.record(40, vec![open_page(1, "Issues", "github.com")]);
        assert!(
            page_reports
                .shown_in_window(
                    40,
                    &DEVELOPER_EDITION_TITLE_BRANDS,
                    "Issues — Firefox Developer Edition"
                )
                .is_some()
        );
    }

    #[test]
    fn developer_edition_title_matches_nothing_under_release_brands() {
        let mut page_reports = BrowserPageReports::default();
        page_reports.record(40, vec![open_page(1, "Issues", "github.com")]);
        assert_eq!(
            page_reports.shown_in_window(
                40,
                &RELEASE_TITLE_BRANDS,
                "Issues — Firefox Developer Edition"
            ),
            None
        );
    }

    #[test]
    fn muted_tab_reads_as_muted_even_when_audible() {
        let mut page_reports = BrowserPageReports::default();
        let mut muted_page = open_page(1, "Song", "music.example.com");
        muted_page.audible = true;
        muted_page.muted = true;
        page_reports.record(40, vec![muted_page]);
        assert_eq!(page_reports.by_browser[&40][0].sound, TabSound::Muted);
    }
}
