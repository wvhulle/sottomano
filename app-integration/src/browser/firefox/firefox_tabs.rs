use std::collections::HashMap;

use procfs::{ProcError, process::Process};
use serde::Deserialize;
pub use sottomano_bus_contract::browser_page_reports::{BrowsingPrivacy, TabSound};
use sottomano_bus_contract::{
    browser_page_reports::{BrowserTabId, BrowserWindowId},
    browser_window_marker::MarkedTitle,
};
use sottomano_compositor_model::{
    compositor_window_facts::{WindowPid, WindowTitle},
    compositor_window_state::CompositorWindow,
};
use sottomano_system_ids::ProcessId;

use super::tab_details::{
    DeviceCaptures, PageAddress, PageDownloads, PageLoad, ReaderMode, ScreenShare, TabAttention,
    TabResidence, ZoomPercent,
};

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
    pub window_id: BrowserWindowId,
    #[serde(rename = "window_title")]
    pub title: String,
    #[serde(rename = "host")]
    pub site: PageSite,
    #[serde(rename = "url")]
    pub address: PageAddress,
    #[serde(rename = "favicon_url")]
    pub favicon: PageFavicon,
    pub sound: TabSound,
    #[serde(rename = "container_name")]
    pub container: PageContainer,
    pub privacy: BrowsingPrivacy,
    pub captures: DeviceCaptures,
    #[serde(rename = "load")]
    pub load_state: PageLoad,
    pub downloads: PageDownloads,
    pub attention: TabAttention,
    pub residence: TabResidence,
    pub screen_share: ScreenShare,
    #[serde(rename = "zoom_percent")]
    pub zoom: ZoomPercent,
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

#[derive(Debug, Clone)]
pub struct ReportingBrowser {
    pub reporter_bus_name: String,
    pub tabs: Vec<FirefoxTab>,
}

#[derive(Debug, Clone, Default)]
pub struct FirefoxTabs {
    pub by_browser: HashMap<ProcessId, ReportingBrowser>,
}

impl FirefoxTabs {
    pub fn record(
        &mut self,
        browser_pid: ProcessId,
        reporter_bus_name: String,
        tabs: Vec<FirefoxTab>,
    ) {
        self.by_browser.insert(
            browser_pid,
            ReportingBrowser {
                reporter_bus_name,
                tabs,
            },
        );
    }

    pub fn forget_departed_reporter(&mut self, departed_bus_name: &str) {
        self.by_browser
            .retain(|_, browser| browser.reporter_bus_name != departed_bus_name);
    }

    pub fn forget_exited_browsers(&mut self) {
        self.by_browser
            .retain(|browser_pid, _| match Process::try_from(*browser_pid) {
                Ok(_) => true,
                Err(ProcError::NotFound(_)) => false,
                Err(lookup_failure) => {
                    tracing::debug!(browser_pid = %browser_pid, error = %lookup_failure, "reporting browser is unreadable");
                    true
                }
            });
    }

    #[must_use]
    pub fn shown_in(&self, window: &CompositorWindow) -> Option<&FirefoxTab> {
        let WindowPid::Reported(browser_pid) = window.pid else {
            return None;
        };
        let WindowTitle::Titled(raw_title) = &window.title else {
            return None;
        };
        let MarkedTitle::Marked { browser_window, .. } = MarkedTitle::from(raw_title.as_str())
        else {
            return None;
        };
        self.by_browser
            .get(&browser_pid)?
            .tabs
            .iter()
            .find(|tab| tab.window_id == browser_window)
    }
}

#[cfg(test)]
mod tests {
    use sottomano_bus_contract::browser_window_marker::window_marker;
    use sottomano_compositor_model::{
        compositor_ids::WindowId, compositor_test_windows::unplaced_compositor_window,
        compositor_window_facts::WindowAppId,
    };

    use super::*;
    use crate::browser::firefox::tab_details::CaptureActivity;

    const BROWSER: ProcessId = ProcessId::known(40);
    const OTHER_BROWSER: ProcessId = ProcessId::known(41);
    const FIREFOX_WINDOW: WindowId = WindowId::known(1);
    const REPORTER: &str = ":1.40";

    fn tab_in(window: BrowserWindowId, title: &str, host: &str) -> FirefoxTab {
        serde_json::from_value(serde_json::json!({
            "tab_id": i32::from(window),
            "window_id": i32::from(window),
            "window_title": title,
            "host": host,
            "url": format!("https://{host}/"),
            "favicon_url": "",
            "sound": "silent",
            "container_name": "",
            "privacy": "regular",
            "captures": {"camera": false, "microphone": false, "screen": false},
            "load": "loaded",
            "downloads": {"active": 0, "received": 0, "total": 0},
            "attention": "calm",
            "residence": "loaded",
            "screen_share": "off",
            "zoom_percent": 100,
            "reader_mode": "unavailable",
        }))
        .unwrap()
    }

    fn firefox_window(browser: ProcessId, title: &str) -> CompositorWindow {
        CompositorWindow {
            app_id: WindowAppId::Reported("firefox".to_owned()),
            pid: WindowPid::Reported(browser),
            title: WindowTitle::Titled(title.to_owned()),
            ..unplaced_compositor_window(FIREFOX_WINDOW)
        }
    }

    fn marked(window: BrowserWindowId, title: &str) -> String {
        format!("{}{title}", window_marker(window))
    }

    fn recorded_tabs(browser: ProcessId, tabs: Vec<FirefoxTab>) -> FirefoxTabs {
        let mut firefox_tabs = FirefoxTabs::default();
        firefox_tabs.record(browser, REPORTER.to_owned(), tabs);
        firefox_tabs
    }

    #[test]
    fn a_report_decodes_into_domain_values() {
        let decoded: FirefoxTab = serde_json::from_str(
            r#"{"tab_id":7,"window_id":3,"window_title":"Call","host":"meet.example.com","url":"https://meet.example.com/","favicon_url":"","sound":"audible","container_name":"Work","privacy":"regular","captures":{"camera":true,"microphone":false,"screen":true},"load":"loading","downloads":{"active":0,"received":0,"total":0},"attention":"requested","residence":"unloaded","screen_share":"window","zoom_percent":133,"reader_mode":"off"}"#,
        )
        .unwrap();
        assert_eq!(decoded.window_id, BrowserWindowId::from(3));
        assert_eq!(
            decoded.site,
            PageSite::Hosted("meet.example.com".to_owned())
        );
        assert_eq!(decoded.favicon, PageFavicon::Missing);
        assert_eq!(decoded.container, PageContainer::Named("Work".to_owned()));
        assert_eq!(decoded.captures.camera, CaptureActivity::Capturing);
        assert_eq!(decoded.load_state, PageLoad::Loading);
        assert_eq!(decoded.downloads, PageDownloads::Idle);
        assert_eq!(decoded.attention, TabAttention::Requested);
        assert_eq!(decoded.residence, TabResidence::Unloaded);
        assert_eq!(decoded.screen_share, ScreenShare::Window);
        assert_eq!(decoded.zoom.to_string(), "133 %");
        assert_eq!(decoded.reader_mode, ReaderMode::Off);
    }

    #[test]
    fn a_marked_window_shows_its_tab_even_when_titles_repeat() {
        let first_window = BrowserWindowId::from(1);
        let second_window = BrowserWindowId::from(2);
        let firefox_tabs = recorded_tabs(
            BROWSER,
            vec![
                tab_in(first_window, "New Tab", "github.com"),
                tab_in(second_window, "New Tab", "mail.example.com"),
            ],
        );
        let shown = firefox_tabs
            .shown_in(&firefox_window(
                BROWSER,
                &marked(second_window, "New Tab — Mozilla Firefox"),
            ))
            .unwrap();
        assert_eq!(shown.tab_id, BrowserTabId::from(2));
    }

    #[test]
    fn an_unmarked_window_shows_no_tab() {
        let firefox_tabs = recorded_tabs(
            BROWSER,
            vec![tab_in(BrowserWindowId::from(1), "Issues", "github.com")],
        );
        assert_eq!(
            firefox_tabs.shown_in(&firefox_window(BROWSER, "Issues — Mozilla Firefox")),
            None
        );
    }

    #[test]
    fn a_window_of_another_browser_shows_no_tab() {
        let window = BrowserWindowId::from(1);
        let firefox_tabs = recorded_tabs(BROWSER, vec![tab_in(window, "Issues", "github.com")]);
        assert_eq!(
            firefox_tabs.shown_in(&firefox_window(
                OTHER_BROWSER,
                &marked(window, "Issues — Mozilla Firefox")
            )),
            None
        );
    }

    #[test]
    fn a_browser_is_forgotten_when_its_reporter_leaves_the_bus() {
        let window = BrowserWindowId::from(3);
        let mut firefox_tabs = recorded_tabs(BROWSER, vec![tab_in(window, "Issues", "github.com")]);
        firefox_tabs.forget_departed_reporter(":1.99");
        assert!(firefox_tabs.by_browser.contains_key(&BROWSER));
        firefox_tabs.forget_departed_reporter(REPORTER);
        assert!(firefox_tabs.by_browser.is_empty());
    }
}
