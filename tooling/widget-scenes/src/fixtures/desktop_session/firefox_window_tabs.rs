use bytesize::ByteSize;
use sottomano_app_integration::browser::firefox::{
    firefox_tabs::{
        BrowsingPrivacy, FirefoxTab, FirefoxTabs, PageContainer, PageFavicon, PageSite, TabSound,
    },
    tab_details::{
        CaptureActivity, DeviceCaptures, PageAddress, PageDownloads, PageLoad, ReaderMode,
        ScreenShare, SizedDownloads, TabAttention, TabResidence, ZoomPercent,
    },
};
use sottomano_bus_contract::{
    browser_page_reports::{BrowserTabId, BrowserWindowId},
    browser_window_marker::window_marker,
};
use sottomano_compositor_model::compositor_ids::WindowId;
use sottomano_surfaces::icon_catalog::favicons::Favicons;
use sottomano_system_ids::ProcessId;

use super::{CODING_WORKSPACE, PlacedWindow};
use crate::fixtures::bundled_app_icons::bundled_icon_handle;

pub(super) const FIREFOX_BROWSER_PID: ProcessId = ProcessId::known(4201);
pub(super) const PULL_REQUESTS_WINDOW: WindowId = WindowId::known(3);
pub(super) const ISSUES_WINDOW: WindowId = WindowId::known(4);
pub const VIDEO_CALL_WINDOW: WindowId = WindowId::known(13);
pub const DOWNLOADING_WINDOW: WindowId = WindowId::known(14);

const FIREFOX_APP_ID: &str = "firefox";

pub(super) const FOCUSED_WORKSPACE_FIREFOX_WINDOWS: &[PlacedWindow] = &[
    PlacedWindow {
        id: PULL_REQUESTS_WINDOW,
        pid: FIREFOX_BROWSER_PID,
        app_id: FIREFOX_APP_ID,
        title: "Pull requests — Mozilla Firefox",
        workspace: CODING_WORKSPACE,
        column: 1,
    },
    PlacedWindow {
        id: ISSUES_WINDOW,
        pid: FIREFOX_BROWSER_PID,
        app_id: FIREFOX_APP_ID,
        title: "Issues — Mozilla Firefox",
        workspace: CODING_WORKSPACE,
        column: 2,
    },
    PlacedWindow {
        id: VIDEO_CALL_WINDOW,
        pid: FIREFOX_BROWSER_PID,
        app_id: FIREFOX_APP_ID,
        title: "Weekly sync — Mozilla Firefox",
        workspace: CODING_WORKSPACE,
        column: 3,
    },
    PlacedWindow {
        id: DOWNLOADING_WINDOW,
        pid: FIREFOX_BROWSER_PID,
        app_id: FIREFOX_APP_ID,
        title: "Field recordings — Mozilla Firefox Private Browsing",
        workspace: CODING_WORKSPACE,
        column: 4,
    },
];

pub(super) struct FirefoxWindowTab {
    compositor_window: WindowId,
    favicon_icon_name: &'static str,
    tab: FirefoxTab,
}

fn calm_tab(
    browser_window: BrowserWindowId,
    shown_tab: BrowserTabId,
    title: &str,
    host: &str,
    page_path: &str,
) -> FirefoxTab {
    FirefoxTab {
        tab_id: shown_tab,
        window_id: browser_window,
        title: title.to_owned(),
        site: PageSite::Hosted(host.to_owned()),
        address: PageAddress::Linked(format!("https://{host}/{page_path}")),
        favicon: PageFavicon::Linked(format!("https://{host}/favicon.ico")),
        sound: TabSound::Silent,
        container: PageContainer::Default,
        privacy: BrowsingPrivacy::Regular,
        captures: DeviceCaptures::default(),
        load_state: PageLoad::Loaded,
        downloads: PageDownloads::Idle,
        attention: TabAttention::Calm,
        residence: TabResidence::Loaded,
        screen_share: ScreenShare::Off,
        zoom: ZoomPercent::ACTUAL_SIZE,
        reader_mode: ReaderMode::Unavailable,
    }
}

pub(super) fn firefox_window_tabs() -> [FirefoxWindowTab; 4] {
    [
        FirefoxWindowTab {
            compositor_window: PULL_REQUESTS_WINDOW,
            favicon_icon_name: "github-desktop",
            tab: calm_tab(
                BrowserWindowId::from(1),
                BrowserTabId::from(11),
                "Pull requests",
                "github.com",
                "weather-station/weather-station/pulls",
            ),
        },
        FirefoxWindowTab {
            compositor_window: ISSUES_WINDOW,
            favicon_icon_name: "github-desktop",
            tab: FirefoxTab {
                attention: TabAttention::Requested,
                ..calm_tab(
                    BrowserWindowId::from(2),
                    BrowserTabId::from(12),
                    "Issues",
                    "github.com",
                    "weather-station/weather-station/issues",
                )
            },
        },
        FirefoxWindowTab {
            compositor_window: VIDEO_CALL_WINDOW,
            favicon_icon_name: "element-desktop",
            tab: FirefoxTab {
                sound: TabSound::Audible,
                container: PageContainer::Named("Work".to_owned()),
                captures: DeviceCaptures {
                    camera: CaptureActivity::Capturing,
                    microphone: CaptureActivity::Capturing,
                    screen: CaptureActivity::Idle,
                },
                ..calm_tab(
                    BrowserWindowId::from(3),
                    BrowserTabId::from(13),
                    "Weekly sync",
                    "call.element.io",
                    "weekly-sync",
                )
            },
        },
        FirefoxWindowTab {
            compositor_window: DOWNLOADING_WINDOW,
            favicon_icon_name: "nextcloud",
            tab: FirefoxTab {
                privacy: BrowsingPrivacy::Private,
                downloads: PageDownloads::Sized(SizedDownloads {
                    received: ByteSize::mib(148),
                    total: ByteSize::mib(412),
                }),
                ..calm_tab(
                    BrowserWindowId::from(4),
                    BrowserTabId::from(14),
                    "Field recordings",
                    "cloud.example.org",
                    "apps/files/field-recordings",
                )
            },
        },
    ]
}

pub(super) fn marked_window_title(
    placed: &PlacedWindow,
    firefox_window_tabs: &[FirefoxWindowTab],
) -> String {
    match firefox_window_tabs
        .iter()
        .find(|firefox_window_tab| firefox_window_tab.compositor_window == placed.id)
    {
        Some(firefox_window_tab) => format!(
            "{}{}",
            window_marker(firefox_window_tab.tab.window_id),
            placed.title
        ),
        None => placed.title.to_owned(),
    }
}

pub(super) fn reported_tabs(firefox_window_tabs: &[FirefoxWindowTab]) -> FirefoxTabs {
    let mut reported_tabs = FirefoxTabs::default();
    reported_tabs.record(
        FIREFOX_BROWSER_PID,
        String::from(":1.40"),
        firefox_window_tabs
            .iter()
            .map(|firefox_window_tab| firefox_window_tab.tab.clone())
            .collect(),
    );
    reported_tabs
}

pub(super) fn bundled_favicons(firefox_window_tabs: &[FirefoxWindowTab]) -> Favicons {
    let mut favicons = Favicons::default();
    favicons
        .cached
        .extend(firefox_window_tabs.iter().filter_map(|firefox_window_tab| {
            Some((
                firefox_window_tab.tab.favicon_url()?.to_owned(),
                bundled_icon_handle(firefox_window_tab.favicon_icon_name),
            ))
        }));
    favicons
}
