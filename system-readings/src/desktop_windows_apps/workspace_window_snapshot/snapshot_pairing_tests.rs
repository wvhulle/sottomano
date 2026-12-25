use sottomano_app_integration::{
    browser::firefox::firefox_tabs::FirefoxTabs, shell_integration::shell_label::ShellReports,
};
use sottomano_compositor_model::{
    compositor_ids::{WindowId, WorkspaceId},
    compositor_test_windows::unplaced_compositor_window,
    compositor_window_facts::{WindowAppId, WindowPid},
    compositor_window_state::{CompositorWindow, CompositorWindowState},
};
use sottomano_system_ids::ProcessId;
use sottomano_toml_config::output_windows::{TerminalAgentUse, WindowAgentsConfig};

use super::Snapshot;
use crate::desktop_windows_apps::terminal_pairing::WindowProcesses;

const KITTY_WINDOW: WindowId = WindowId::known(1);
const FIREFOX_WINDOW: WindowId = WindowId::known(2);
const APP_PROCESS: ProcessId = ProcessId::known(500);

fn app_window(id: WindowId, app_id: &str) -> CompositorWindow {
    CompositorWindow {
        app_id: WindowAppId::Reported(app_id.to_owned()),
        pid: WindowPid::Reported(APP_PROCESS),
        ..unplaced_compositor_window(id)
    }
}

fn listed_window_ids(agents: &WindowAgentsConfig) -> Vec<WindowId> {
    let compositor = CompositorWindowState::indexed_by_id(
        [],
        [
            app_window(KITTY_WINDOW, "kitty"),
            app_window(FIREFOX_WINDOW, "firefox"),
        ],
    );
    let snapshot = Snapshot::derive(
        &compositor,
        &WindowProcesses::default(),
        &ShellReports::default(),
        &FirefoxTabs::default(),
        agents,
    );
    snapshot
        .windows_on_workspace(WorkspaceId::known(1))
        .iter()
        .map(|window_entry| window_entry.id)
        .collect()
}

#[test]
fn a_terminal_waits_for_pairing_while_other_windows_are_listed() {
    assert_eq!(
        listed_window_ids(&WindowAgentsConfig::default()),
        [FIREFOX_WINDOW]
    );
}

#[test]
fn a_terminal_without_an_agent_is_listed_at_once() {
    let kitty_unserved = WindowAgentsConfig {
        kitty: TerminalAgentUse::Disabled,
        ..WindowAgentsConfig::default()
    };
    let mut listed = listed_window_ids(&kitty_unserved);
    listed.sort_unstable();
    assert_eq!(listed, [KITTY_WINDOW, FIREFOX_WINDOW]);
}
