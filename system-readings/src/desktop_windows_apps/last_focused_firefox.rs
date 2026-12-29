use sottomano_app_integration::browser::firefox::firefox_tabs::FirefoxTabs;
use sottomano_bus_contract::browser_page_reports::BrowserTabId;
use sottomano_compositor_model::{
    compositor_window_facts::WindowPid, compositor_window_state::CompositorWindowState,
};
use sottomano_system_ids::ProcessId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LastFocusedFirefox {
    Reporting {
        browser_pid: ProcessId,
        tab_id: BrowserTabId,
    },
    NoFirefox,
}

impl LastFocusedFirefox {
    #[must_use]
    pub fn among(compositor: &CompositorWindowState, firefox_tabs: &FirefoxTabs) -> Self {
        let Some(last_focused_window) = compositor
            .windows
            .values()
            .filter(|window| firefox_tabs.shown_in(window).is_some())
            .max_by_key(|window| window.focused_at_monotonic)
        else {
            return LastFocusedFirefox::NoFirefox;
        };
        let Some(shown_tab) = firefox_tabs.shown_in(last_focused_window) else {
            return LastFocusedFirefox::NoFirefox;
        };
        let WindowPid::Reported(browser_pid) = last_focused_window.pid else {
            return LastFocusedFirefox::NoFirefox;
        };
        LastFocusedFirefox::Reporting {
            browser_pid,
            tab_id: shown_tab.tab_id,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use sottomano_app_integration::browser::firefox::firefox_tabs::{FirefoxTab, FirefoxTabs};
    use sottomano_bus_contract::{
        browser_page_reports::{BrowserTabId, BrowserWindowId},
        browser_window_marker::window_marker,
    };
    use sottomano_compositor_model::{
        compositor_ids::WindowId,
        compositor_test_windows::unplaced_compositor_window,
        compositor_window_facts::{FocusTimestamp, WindowAppId, WindowPid, WindowTitle},
        compositor_window_state::{CompositorWindow, CompositorWindowState},
    };
    use sottomano_system_ids::ProcessId;

    use super::LastFocusedFirefox;

    const BROWSER: ProcessId = ProcessId::known(4100);
    const EARLIER_WINDOW: WindowId = WindowId::known(1);
    const LATER_WINDOW: WindowId = WindowId::known(2);

    fn reported_tab(page: BrowserWindowId) -> FirefoxTab {
        serde_json::from_value(serde_json::json!({
            "tab_id": i32::from(page),
            "window_id": i32::from(page),
            "window_title": "Issues",
            "host": "example.org",
            "url": "https://example.org/",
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

    fn firefox_window(
        window: WindowId,
        page: BrowserWindowId,
        focused_second: u64,
    ) -> CompositorWindow {
        CompositorWindow {
            app_id: WindowAppId::Reported("firefox".to_owned()),
            pid: WindowPid::Reported(BROWSER),
            title: WindowTitle::Titled(format!("{}Issues — Mozilla Firefox", window_marker(page))),
            focused_at_monotonic: FocusTimestamp::FocusedAt(Duration::from_secs(focused_second)),
            ..unplaced_compositor_window(window)
        }
    }

    fn reporting(pages: [BrowserWindowId; 2]) -> FirefoxTabs {
        let mut firefox_tabs = FirefoxTabs::default();
        firefox_tabs.record(
            BROWSER,
            ":1.40".to_owned(),
            pages.into_iter().map(reported_tab).collect(),
        );
        firefox_tabs
    }

    #[test]
    fn the_firefox_window_focused_last_is_asked() {
        let compositor = CompositorWindowState::indexed_by_id(
            [],
            [
                firefox_window(EARLIER_WINDOW, BrowserWindowId::from(11), 10),
                firefox_window(LATER_WINDOW, BrowserWindowId::from(12), 20),
            ],
        );
        assert_eq!(
            LastFocusedFirefox::among(
                &compositor,
                &reporting([BrowserWindowId::from(11), BrowserWindowId::from(12)])
            ),
            LastFocusedFirefox::Reporting {
                browser_pid: BROWSER,
                tab_id: BrowserTabId::from(i32::from(BrowserWindowId::from(12))),
            }
        );
    }

    #[test]
    fn a_firefox_without_reports_is_not_asked() {
        let compositor = CompositorWindowState::indexed_by_id(
            [],
            [firefox_window(
                EARLIER_WINDOW,
                BrowserWindowId::from(11),
                10,
            )],
        );
        assert_eq!(
            LastFocusedFirefox::among(&compositor, &FirefoxTabs::default()),
            LastFocusedFirefox::NoFirefox
        );
    }
}
