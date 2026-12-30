use sottomano_bus_contract::{
    browser_page_reports::BrowserWindowId, browser_window_marker::window_marker,
};
use sottomano_compositor_model::{
    compositor_ids::WindowId,
    compositor_test_windows::unplaced_compositor_window,
    compositor_window_facts::{WindowPid, WindowTitle},
    compositor_window_state::{CompositorWindow, CompositorWindowState},
};
use sottomano_system_ids::ProcessId;

use super::Placement;

fn firefox_window(window: WindowId, browser: ProcessId, browser_window: i32) -> CompositorWindow {
    CompositorWindow {
        pid: WindowPid::Reported(browser),
        title: WindowTitle::Titled(format!(
            "{}Downloads",
            window_marker(BrowserWindowId::from(browser_window))
        )),
        ..unplaced_compositor_window(window)
    }
}

#[test]
fn a_browser_window_is_found_within_the_senders_own_browser() {
    let own_browser = ProcessId::known(100);
    let other_browser = ProcessId::known(200);
    let native_host = ProcessId::known(101);
    let placement = Placement::derive(&CompositorWindowState::indexed_by_id(
        [],
        [
            firefox_window(WindowId::from(1), own_browser, 3),
            firefox_window(WindowId::from(2), own_browser, 4),
            firefox_window(WindowId::from(3), other_browser, 4),
        ],
    ));
    let sender_ancestry = [native_host, own_browser];
    assert_eq!(
        placement.browser_window(&sender_ancestry, BrowserWindowId::from(4)),
        Some(WindowId::from(2))
    );
    assert_eq!(
        placement.browser_window(&sender_ancestry, BrowserWindowId::from(9)),
        None
    );
}
