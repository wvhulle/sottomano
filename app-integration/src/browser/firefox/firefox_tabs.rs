use std::collections::HashMap;

use procfs::{ProcError, process::Process};
use serde::Deserialize;
use sottomano_compositor_model::{
    compositor_window_facts::{WindowAppId, WindowPid, WindowTitle},
    compositor_window_state::CompositorWindow,
};
pub use sottomano_ctl::browser_page_reports::{BrowsingPrivacy, TabSound};
use sottomano_ctl::{
    browser_page_reports::{BrowserProcessId, BrowserTabId, BrowserWindowId},
    browser_window_marker::MarkedTitle,
};

use super::{
    firefox_title_brands,
    tab_details::{
        DeviceCaptures, PageAddress, PageDownloads, PageLoad, ReaderMode, ScreenShare,
        TabAttention, TabResidence, ZoomPercent,
    },
};
use crate::split_app_title::title_without_brand;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "String")]
pub enum PageSite {
    Hosted(String),
    Hostless,
}

impl From<String> for PageSite {
    fn from(host: String) -> Self {
        if host.is_empty() {
            PageSite::Hostless
        } else {
            PageSite::Hosted(host)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "String")]
pub enum PageFavicon {
    Linked(String),
    Missing,
}

impl From<String> for PageFavicon {
    fn from(favicon_url: String) -> Self {
        if favicon_url.is_empty() {
            PageFavicon::Missing
        } else {
            PageFavicon::Linked(favicon_url)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "String")]
pub enum PageContainer {
    Default,
    Named(String),
}

impl From<String> for PageContainer {
    fn from(container_name: String) -> Self {
        if container_name.is_empty() {
            PageContainer::Default
        } else {
            PageContainer::Named(container_name)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FirefoxTab {
    pub tab_id: BrowserTabId,
    #[serde(default)]
    pub window_id: BrowserWindowId,
    #[serde(rename = "window_title")]
    pub title: String,
    #[serde(rename = "host")]
    pub site: PageSite,
    #[serde(rename = "url", default)]
    pub address: PageAddress,
    #[serde(rename = "favicon_url")]
    pub favicon: PageFavicon,
    pub sound: TabSound,
    #[serde(rename = "container_name")]
    pub container: PageContainer,
    pub privacy: BrowsingPrivacy,
    #[serde(default)]
    pub captures: DeviceCaptures,
    #[serde(rename = "load", default)]
    pub load_state: PageLoad,
    #[serde(default)]
    pub downloads: PageDownloads,
    #[serde(default)]
    pub attention: TabAttention,
    #[serde(default)]
    pub residence: TabResidence,
    #[serde(default)]
    pub screen_share: ScreenShare,
    #[serde(rename = "zoom_percent", default)]
    pub zoom: ZoomPercent,
    #[serde(default)]
    pub reader_mode: ReaderMode,
}

impl FirefoxTab {
    #[must_use]
    pub fn favicon_url(&self) -> Option<&str> {
        match &self.favicon {
            PageFavicon::Linked(favicon_url) => Some(favicon_url),
            PageFavicon::Missing => None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct FirefoxTabs {
    pub by_browser: HashMap<BrowserProcessId, Vec<FirefoxTab>>,
}

impl FirefoxTabs {
    pub fn record(&mut self, browser_pid: BrowserProcessId, tabs: Vec<FirefoxTab>) {
        self.by_browser.insert(browser_pid, tabs);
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
    pub fn shown_in(&self, window: &CompositorWindow) -> Option<&FirefoxTab> {
        let WindowAppId::Reported(app_id) = &window.app_id else {
            return None;
        };
        let title_brands = firefox_title_brands(app_id)?;
        let WindowPid::Reported(browser_pid) = window.pid else {
            return None;
        };
        let WindowTitle::Titled(raw_title) = &window.title else {
            return None;
        };
        let tabs = self.by_browser.get(&BrowserProcessId(browser_pid))?;
        let window_title = match MarkedTitle::from(raw_title.as_str()) {
            MarkedTitle::Marked { browser_window, .. } => {
                return tabs.iter().find(|tab| tab.window_id == browser_window);
            }
            MarkedTitle::Unmarked { title } => title,
        };
        let Some(tab_title) = title_without_brand(window_title, title_brands) else {
            tracing::debug!(
                browser_pid,
                window_title,
                ?title_brands,
                "browser window title carries none of its edition's brands"
            );
            return None;
        };
        let matching_tabs: Vec<&FirefoxTab> =
            tabs.iter().filter(|tab| tab.title == tab_title).collect();
        let [matched_tab] = matching_tabs.as_slice() else {
            let reported_titles: Vec<&str> = tabs.iter().map(|tab| tab.title.as_str()).collect();
            tracing::debug!(
                browser_pid,
                tab_title,
                matching_tabs = matching_tabs.len(),
                ?reported_titles,
                "browser window matches no single reported tab"
            );
            return None;
        };
        Some(matched_tab)
    }
}

#[cfg(test)]
mod tests {
    use sottomano_compositor_model::compositor_test_windows::unplaced_compositor_window;
    use sottomano_ctl::browser_window_marker::window_marker;

    use super::*;
    use crate::browser::firefox::tab_details::CaptureActivity;

    fn tab(tab_id: i32, title: &str, host: &str) -> FirefoxTab {
        serde_json::from_value(serde_json::json!({
            "tab_id": tab_id,
            "window_id": tab_id,
            "window_title": title,
            "host": host,
            "url": format!("https://{host}/"),
            "favicon_url": "",
            "sound": "silent",
            "container_name": "",
            "privacy": "regular",
        }))
        .unwrap()
    }

    fn firefox_window(app_id: &str, browser_pid: i32, title: &str) -> CompositorWindow {
        CompositorWindow {
            app_id: WindowAppId::Reported(app_id.to_owned()),
            pid: WindowPid::Reported(browser_pid),
            title: WindowTitle::Titled(title.to_owned()),
            ..unplaced_compositor_window(1)
        }
    }

    fn tabs_of(browser_pid: i32, tabs: Vec<FirefoxTab>) -> FirefoxTabs {
        let mut firefox_tabs = FirefoxTabs::default();
        firefox_tabs.record(BrowserProcessId(browser_pid), tabs);
        firefox_tabs
    }

    #[test]
    fn a_full_report_decodes_into_domain_values() {
        let decoded: FirefoxTab = serde_json::from_str(
            r#"{"tab_id":7,"window_id":3,"window_title":"Issues","host":"github.com","url":"https://github.com/issues","favicon_url":"","sound":"audible","container_name":"Work","privacy":"regular","captures":{"camera":true,"microphone":false,"screen":false},"load":"loading","downloads":{"active":0,"received":0,"total":0}}"#,
        )
        .unwrap();
        assert_eq!(decoded.window_id, BrowserWindowId(3));
        assert_eq!(decoded.site, PageSite::Hosted("github.com".to_owned()));
        assert_eq!(decoded.favicon, PageFavicon::Missing);
        assert_eq!(decoded.container, PageContainer::Named("Work".to_owned()));
        assert_eq!(decoded.captures.camera, CaptureActivity::Capturing);
        assert_eq!(decoded.load_state, PageLoad::Loading);
        assert_eq!(decoded.downloads, PageDownloads::Idle);
    }

    #[test]
    fn a_report_from_an_older_extension_decodes_with_defaults() {
        let decoded: FirefoxTab = serde_json::from_str(
            r#"{"tab_id":7,"window_title":"Issues","host":"","favicon_url":"","sound":"silent","container_name":"","privacy":"private"}"#,
        )
        .unwrap();
        assert_eq!(decoded.window_id, BrowserWindowId::WINDOW_ID_NONE);
        assert_eq!(decoded.site, PageSite::Hostless);
        assert_eq!(decoded.address, PageAddress::Missing);
        assert_eq!(decoded.load_state, PageLoad::Loaded);
        assert_eq!(decoded.downloads, PageDownloads::Idle);
        assert_eq!(decoded.attention, TabAttention::Calm);
        assert_eq!(decoded.residence, TabResidence::Loaded);
        assert_eq!(decoded.screen_share, ScreenShare::Off);
        assert_eq!(decoded.zoom, ZoomPercent::ACTUAL_SIZE);
        assert_eq!(decoded.reader_mode, ReaderMode::Unavailable);
    }

    #[test]
    fn the_newer_tab_facts_decode() {
        let decoded: FirefoxTab = serde_json::from_str(
            r#"{"tab_id":7,"window_title":"Call","host":"meet.example.com","favicon_url":"","sound":"silent","container_name":"","privacy":"regular","attention":"requested","residence":"unloaded","screen_share":"window","zoom_percent":133,"reader_mode":"off"}"#,
        )
        .unwrap();
        assert_eq!(decoded.attention, TabAttention::Requested);
        assert_eq!(decoded.residence, TabResidence::Unloaded);
        assert_eq!(decoded.screen_share, ScreenShare::Window);
        assert_eq!(decoded.zoom, ZoomPercent(133));
        assert_eq!(decoded.reader_mode, ReaderMode::Off);
    }

    #[test]
    fn window_shows_the_tab_with_its_title() {
        let firefox_tabs = tabs_of(
            40,
            vec![
                tab(1, "Issues", "github.com"),
                tab(2, "Inbox", "mail.example.com"),
            ],
        );
        let shown = firefox_tabs
            .shown_in(&firefox_window("firefox", 40, "Issues — Mozilla Firefox"))
            .unwrap();
        assert_eq!(shown.site, PageSite::Hosted("github.com".to_owned()));
    }

    #[test]
    fn a_marked_window_shows_its_tab_even_when_titles_repeat() {
        let firefox_tabs = tabs_of(
            40,
            vec![
                tab(1, "New Tab", "github.com"),
                tab(2, "New Tab", "mail.example.com"),
            ],
        );
        let marked_title = format!(
            "{}New Tab — Mozilla Firefox",
            window_marker(BrowserWindowId(2))
        );
        let shown = firefox_tabs
            .shown_in(&firefox_window("firefox", 40, &marked_title))
            .unwrap();
        assert_eq!(shown.tab_id, BrowserTabId(2));
    }

    #[test]
    fn window_of_another_browser_shows_nothing() {
        let firefox_tabs = tabs_of(40, vec![tab(1, "Issues", "github.com")]);
        assert_eq!(
            firefox_tabs.shown_in(&firefox_window("firefox", 41, "Issues — Mozilla Firefox")),
            None
        );
    }

    #[test]
    fn unreported_title_shows_nothing() {
        let firefox_tabs = tabs_of(40, vec![tab(1, "Issues", "github.com")]);
        assert_eq!(
            firefox_tabs.shown_in(&firefox_window("firefox", 40, "Pulls — Mozilla Firefox")),
            None
        );
    }

    #[test]
    fn duplicate_titles_show_nothing() {
        let firefox_tabs = tabs_of(
            40,
            vec![tab(1, "Home", "github.com"), tab(2, "Home", "gitlab.com")],
        );
        assert_eq!(
            firefox_tabs.shown_in(&firefox_window("firefox", 40, "Home — Mozilla Firefox")),
            None
        );
    }

    #[test]
    fn private_window_shows_its_tab() {
        let firefox_tabs = tabs_of(40, vec![tab(1, "Issues", "github.com")]);
        assert!(
            firefox_tabs
                .shown_in(&firefox_window(
                    "firefox",
                    40,
                    "Issues — Mozilla Firefox Private Browsing"
                ))
                .is_some()
        );
    }

    #[test]
    fn developer_edition_window_shows_its_tab() {
        let firefox_tabs = tabs_of(40, vec![tab(1, "Issues", "github.com")]);
        assert!(
            firefox_tabs
                .shown_in(&firefox_window(
                    "firefox-devedition",
                    40,
                    "Issues — Firefox Developer Edition"
                ))
                .is_some()
        );
    }

    #[test]
    fn developer_edition_title_shows_nothing_under_release_brands() {
        let firefox_tabs = tabs_of(40, vec![tab(1, "Issues", "github.com")]);
        assert_eq!(
            firefox_tabs.shown_in(&firefox_window(
                "firefox",
                40,
                "Issues — Firefox Developer Edition"
            )),
            None
        );
    }
}
