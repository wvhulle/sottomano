use std::collections::HashMap;

use procfs::{ProcError, process::Process};
use serde::Deserialize;
use sottomano_compositor_model::{
    compositor_window_facts::{WindowPid, WindowTitle},
    compositor_window_state::CompositorWindow,
};
pub use sottomano_ctl::browser_page_reports::{BrowsingPrivacy, TabSound};
use sottomano_ctl::{
    browser_page_reports::{BrowserTabId, BrowserWindowId},
    browser_window_marker::MarkedTitle,
    system_ids::ProcessId,
};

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

#[derive(Debug, Clone, Default)]
pub struct FirefoxTabs {
    pub by_browser: HashMap<ProcessId, Vec<FirefoxTab>>,
}

impl FirefoxTabs {
    pub fn record(&mut self, browser_pid: ProcessId, tabs: Vec<FirefoxTab>) {
        self.by_browser.insert(browser_pid, tabs);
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
            .iter()
            .find(|tab| tab.window_id == browser_window)
    }
}

#[cfg(test)]
mod tests {
    use sottomano_compositor_model::{
        compositor_test_windows::unplaced_compositor_window, compositor_window_facts::WindowAppId,
    };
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

    fn firefox_window(browser_pid: i32, title: &str) -> CompositorWindow {
        CompositorWindow {
            app_id: WindowAppId::Reported("firefox".to_owned()),
            pid: WindowPid::Reported(ProcessId::try_from(browser_pid).unwrap()),
            title: WindowTitle::Titled(title.to_owned()),
            ..unplaced_compositor_window(1)
        }
    }

    fn marked(window_number: i32, title: &str) -> String {
        format!(
            "{}{title}",
            window_marker(BrowserWindowId::from(window_number))
        )
    }

    fn tabs_of(browser_pid: i32, tabs: Vec<FirefoxTab>) -> FirefoxTabs {
        let mut firefox_tabs = FirefoxTabs::default();
        firefox_tabs.record(ProcessId::try_from(browser_pid).unwrap(), tabs);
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
        let firefox_tabs = tabs_of(
            40,
            vec![
                tab(1, "New Tab", "github.com"),
                tab(2, "New Tab", "mail.example.com"),
            ],
        );
        let shown = firefox_tabs
            .shown_in(&firefox_window(40, &marked(2, "New Tab — Mozilla Firefox")))
            .unwrap();
        assert_eq!(shown.tab_id, BrowserTabId::from(2));
    }

    #[test]
    fn an_unmarked_window_shows_no_tab() {
        let firefox_tabs = tabs_of(40, vec![tab(1, "Issues", "github.com")]);
        assert_eq!(
            firefox_tabs.shown_in(&firefox_window(40, "Issues — Mozilla Firefox")),
            None
        );
    }

    #[test]
    fn a_window_of_another_browser_shows_no_tab() {
        let firefox_tabs = tabs_of(40, vec![tab(1, "Issues", "github.com")]);
        assert_eq!(
            firefox_tabs.shown_in(&firefox_window(41, &marked(1, "Issues — Mozilla Firefox"))),
            None
        );
    }
}
