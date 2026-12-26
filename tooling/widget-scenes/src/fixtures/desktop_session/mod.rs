use sottomano_app_integration::shell_integration::shell_label::{
    ForegroundActivity, ShellReports, TerminalShellLabel, WorkingLocation,
};
use sottomano_compositor_model::{
    compositor_ids::{WindowId, WorkspaceId},
    compositor_test_windows::{unnamed_compositor_workspace, unplaced_compositor_window},
    compositor_window_facts::{
        ScrollingPosition, WindowAppId, WindowFocus, WindowPid, WindowTitle, WindowWorkspace,
        WorkspaceActiveWindow, WorkspaceActivity, WorkspaceName, WorkspaceOutput,
    },
    compositor_window_state::{
        CompositorWindow, CompositorWindowLayout, CompositorWindowState, CompositorWorkspace,
    },
};
use sottomano_surfaces::{
    hover_cards::latest_source_value::LatestSourceValue,
    window_list::{OutputWindows, WindowRowLayout, window_preferences::WindowPreferenceMessage},
};
use sottomano_system_ids::ProcessId;
use sottomano_system_readings::desktop_windows_apps::{
    desktop_entries::DesktopEntries, terminal_pairing::WindowProcesses,
    workspace_window_snapshot::Snapshot,
};
use sottomano_toml_config::window_list::{TerminalAgentUse, WindowAgentsConfig};

use crate::{
    fixtures::bundled_app_icons::bundled_app_icon,
    showcased_group::{
        SHOWCASE_OUTPUT, ShowcasedGroup, showcased_desktop_session::ShowcasedDesktopSession,
    },
};

pub mod firefox_hover_inspection;
pub mod firefox_window_tabs;
pub mod terminal_hover_inspection;

use firefox_window_tabs::{
    DOWNLOADING_WINDOW, FIREFOX_BROWSER_PID, FirefoxWindowTab, ISSUES_WINDOW, PULL_REQUESTS_WINDOW,
    VIDEO_CALL_WINDOW,
};

const CODING_WORKSPACE: WorkspaceId = WorkspaceId::known(1);
const BROWSING_WORKSPACE: WorkspaceId = WorkspaceId::known(2);
const CHAT_WORKSPACE: WorkspaceId = WorkspaceId::known(3);
const MAIL_WORKSPACE: WorkspaceId = WorkspaceId::known(4);
const NOTES_WORKSPACE: WorkspaceId = WorkspaceId::known(5);
const DESIGN_WORKSPACE: WorkspaceId = WorkspaceId::known(6);
const WRITING_WORKSPACE: WorkspaceId = WorkspaceId::known(7);
const VIDEO_WORKSPACE: WorkspaceId = WorkspaceId::known(8);
const GAMES_WORKSPACE: WorkspaceId = WorkspaceId::known(9);
const BOTTOM_BAR_WORKSPACE_COUNT: usize = 3;
const TERMINAL_WINDOW: WindowId = WindowId::known(2);
const TERMINAL_PID: ProcessId = ProcessId::known(4200);

const NAMED_WORKSPACES: &[NamedWorkspace] = &[
    NamedWorkspace {
        id: CODING_WORKSPACE,
        index: 1,
        name: "code",
        active_window: TERMINAL_WINDOW,
    },
    NamedWorkspace {
        id: BROWSING_WORKSPACE,
        index: 2,
        name: "web",
        active_window: ISSUES_WINDOW,
    },
    NamedWorkspace {
        id: CHAT_WORKSPACE,
        index: 3,
        name: "chat",
        active_window: WindowId::known(5),
    },
    NamedWorkspace {
        id: MAIL_WORKSPACE,
        index: 4,
        name: "mail",
        active_window: WindowId::known(6),
    },
    NamedWorkspace {
        id: NOTES_WORKSPACE,
        index: 5,
        name: "notes",
        active_window: WindowId::known(7),
    },
    NamedWorkspace {
        id: DESIGN_WORKSPACE,
        index: 6,
        name: "design",
        active_window: WindowId::known(8),
    },
    NamedWorkspace {
        id: WRITING_WORKSPACE,
        index: 7,
        name: "docs",
        active_window: WindowId::known(10),
    },
    NamedWorkspace {
        id: VIDEO_WORKSPACE,
        index: 8,
        name: "video",
        active_window: WindowId::known(11),
    },
    NamedWorkspace {
        id: GAMES_WORKSPACE,
        index: 9,
        name: "games",
        active_window: WindowId::known(12),
    },
];

const PLACED_WINDOWS: &[PlacedWindow] = &[
    PlacedWindow {
        id: WindowId::known(1),
        pid: ProcessId::known(4199),
        app_id: "org.gnome.Nautilus",
        title: "Pictures",
        workspace: CODING_WORKSPACE,
        column: 1,
    },
    PlacedWindow {
        id: TERMINAL_WINDOW,
        pid: TERMINAL_PID,
        app_id: "foot",
        title: "~/projects/weather-station",
        workspace: CODING_WORKSPACE,
        column: 2,
    },
    PlacedWindow {
        id: PULL_REQUESTS_WINDOW,
        pid: FIREFOX_BROWSER_PID,
        app_id: "firefox",
        title: "Pull requests — Mozilla Firefox",
        workspace: BROWSING_WORKSPACE,
        column: 1,
    },
    PlacedWindow {
        id: ISSUES_WINDOW,
        pid: FIREFOX_BROWSER_PID,
        app_id: "firefox",
        title: "Issues — Mozilla Firefox",
        workspace: BROWSING_WORKSPACE,
        column: 2,
    },
    PlacedWindow {
        id: VIDEO_CALL_WINDOW,
        pid: FIREFOX_BROWSER_PID,
        app_id: "firefox",
        title: "Weekly sync — Mozilla Firefox",
        workspace: BROWSING_WORKSPACE,
        column: 3,
    },
    PlacedWindow {
        id: DOWNLOADING_WINDOW,
        pid: FIREFOX_BROWSER_PID,
        app_id: "firefox",
        title: "Field recordings — Mozilla Firefox Private Browsing",
        workspace: BROWSING_WORKSPACE,
        column: 4,
    },
    PlacedWindow {
        id: WindowId::known(5),
        pid: ProcessId::known(4203),
        app_id: "org.telegram.desktop",
        title: "Telegram",
        workspace: CHAT_WORKSPACE,
        column: 1,
    },
    PlacedWindow {
        id: WindowId::known(6),
        pid: ProcessId::known(4204),
        app_id: "thunderbird",
        title: "Inbox — Thunderbird",
        workspace: MAIL_WORKSPACE,
        column: 1,
    },
    PlacedWindow {
        id: WindowId::known(7),
        pid: ProcessId::known(4205),
        app_id: "obsidian",
        title: "Reading list — Obsidian",
        workspace: NOTES_WORKSPACE,
        column: 1,
    },
    PlacedWindow {
        id: WindowId::known(8),
        pid: ProcessId::known(4206),
        app_id: "org.inkscape.Inkscape",
        title: "logo.svg — Inkscape",
        workspace: DESIGN_WORKSPACE,
        column: 1,
    },
    PlacedWindow {
        id: WindowId::known(9),
        pid: ProcessId::known(4207),
        app_id: "gimp",
        title: "poster.xcf — GIMP",
        workspace: DESIGN_WORKSPACE,
        column: 2,
    },
    PlacedWindow {
        id: WindowId::known(10),
        pid: ProcessId::known(4208),
        app_id: "libreoffice-writer",
        title: "report.odt — LibreOffice Writer",
        workspace: WRITING_WORKSPACE,
        column: 1,
    },
    PlacedWindow {
        id: WindowId::known(11),
        pid: ProcessId::known(4209),
        app_id: "vlc",
        title: "VLC media player",
        workspace: VIDEO_WORKSPACE,
        column: 1,
    },
    PlacedWindow {
        id: WindowId::known(12),
        pid: ProcessId::known(4210),
        app_id: "steam",
        title: "Steam",
        workspace: GAMES_WORKSPACE,
        column: 1,
    },
];

const KITTY_APP_ID: &str = "kitty";
const PROJECT_DIRECTORY: &str = "weather-station";
const NOTES_DIRECTORY: &str = "~/notes";
const SECOND_PROJECT_TERMINAL: WindowId = WindowId::known(21);
const IDLE_PROJECT_TERMINAL: WindowId = WindowId::known(22);
const NOTES_TERMINAL: WindowId = WindowId::known(23);

const KITTY_TERMINALS: &[PlacedWindow] = &[
    PlacedWindow {
        id: SECOND_PROJECT_TERMINAL,
        pid: ProcessId::known(4219),
        app_id: KITTY_APP_ID,
        title: "hx src/main.rs",
        workspace: CODING_WORKSPACE,
        column: 1,
    },
    PlacedWindow {
        id: TERMINAL_WINDOW,
        pid: TERMINAL_PID,
        app_id: KITTY_APP_ID,
        title: "cargo test",
        workspace: CODING_WORKSPACE,
        column: 2,
    },
    PlacedWindow {
        id: IDLE_PROJECT_TERMINAL,
        pid: ProcessId::known(4220),
        app_id: KITTY_APP_ID,
        title: "weather-station",
        workspace: CODING_WORKSPACE,
        column: 3,
    },
    PlacedWindow {
        id: NOTES_TERMINAL,
        pid: ProcessId::known(4221),
        app_id: KITTY_APP_ID,
        title: "jj log",
        workspace: CODING_WORKSPACE,
        column: 4,
    },
    PlacedWindow {
        id: WindowId::known(24),
        pid: ProcessId::known(4222),
        app_id: "org.gnome.Nautilus",
        title: "Pictures",
        workspace: CODING_WORKSPACE,
        column: 5,
    },
];

struct NamedWorkspace {
    id: WorkspaceId,
    index: u8,
    name: &'static str,
    active_window: WindowId,
}

struct PlacedWindow {
    id: WindowId,
    pid: ProcessId,
    app_id: &'static str,
    title: &'static str,
    workspace: WorkspaceId,
    column: usize,
}

pub fn bottom_bar() -> ShowcasedGroup {
    ShowcasedGroup::BottomPanel(Box::new(session(
        &NAMED_WORKSPACES[..BOTTOM_BAR_WORKSPACE_COUNT],
        PLACED_WINDOWS,
        &WindowProcesses::default(),
        &ShellReports::default(),
        WindowRowLayout::default(),
    )))
}

pub fn firefox_windows_reporting_tabs() -> ShowcasedGroup {
    ShowcasedGroup::BottomPanel(Box::new(session(
        &NAMED_WORKSPACES[..BOTTOM_BAR_WORKSPACE_COUNT],
        firefox_window_tabs::FOCUSED_WORKSPACE_FIREFOX_WINDOWS,
        &WindowProcesses::default(),
        &ShellReports::default(),
        WindowRowLayout::default(),
    )))
}

pub fn terminals_grouped_by_directory() -> ShowcasedGroup {
    terminals_in_layout(WindowRowLayout::GroupedByLocation)
}

fn terminals_in_layout(window_row_layout: WindowRowLayout) -> ShowcasedGroup {
    ShowcasedGroup::BottomPanel(Box::new(session(
        &NAMED_WORKSPACES[..BOTTOM_BAR_WORKSPACE_COUNT],
        KITTY_TERMINALS,
        &kitty_terminal_processes(),
        &kitty_terminal_reports(),
        window_row_layout,
    )))
}

fn terminal_label_in(
    directory: &str,
    foreground_activity: ForegroundActivity,
) -> TerminalShellLabel {
    TerminalShellLabel {
        working_location: WorkingLocation::LocalDirectory(directory.to_owned()),
        foreground_activity,
    }
}

fn typed_command(command_line: &str) -> ForegroundActivity {
    ForegroundActivity::ShellCommand {
        command_line: command_line.to_owned(),
    }
}

fn kitty_terminal_shells() -> [LabelledTerminal; 4] {
    [
        LabelledTerminal {
            window: SECOND_PROJECT_TERMINAL,
            shell: ProcessId::known(4219),
            label: terminal_label_in(PROJECT_DIRECTORY, typed_command("hx src/main.rs")),
        },
        LabelledTerminal {
            window: TERMINAL_WINDOW,
            shell: ProcessId::known(4200),
            label: terminal_label_in(PROJECT_DIRECTORY, typed_command("cargo test")),
        },
        LabelledTerminal {
            window: IDLE_PROJECT_TERMINAL,
            shell: ProcessId::known(4220),
            label: terminal_label_in(
                PROJECT_DIRECTORY,
                ForegroundActivity::ShellPrompt {
                    shell_name: "nu".to_owned(),
                },
            ),
        },
        LabelledTerminal {
            window: NOTES_TERMINAL,
            shell: ProcessId::known(4221),
            label: terminal_label_in(NOTES_DIRECTORY, typed_command("jj log")),
        },
    ]
}

struct LabelledTerminal {
    window: WindowId,
    shell: ProcessId,
    label: TerminalShellLabel,
}

fn kitty_terminal_processes() -> WindowProcesses {
    kitty_terminal_shells()
        .into_iter()
        .fold(WindowProcesses::default(), |processes, terminal| {
            processes.with_terminal_shells(terminal.window, vec![terminal.shell])
        })
}

fn kitty_terminal_reports() -> ShellReports {
    kitty_terminal_shells().into_iter().fold(
        ShellReports::default(),
        |mut shell_reports, terminal| {
            shell_reports
                .by_shell
                .insert(terminal.shell, terminal.label);
            shell_reports
        },
    )
}

fn session(
    shown_workspaces: &[NamedWorkspace],
    placed_windows: &[PlacedWindow],
    window_processes: &WindowProcesses,
    shell_reports: &ShellReports,
    window_row_layout: WindowRowLayout,
) -> ShowcasedDesktopSession {
    let shown_windows: Vec<&PlacedWindow> = placed_windows
        .iter()
        .filter(|placed| {
            shown_workspaces
                .iter()
                .any(|named| named.id == placed.workspace)
        })
        .collect();
    let firefox_window_tabs = firefox_window_tabs::firefox_window_tabs();
    let compositor = CompositorWindowState::indexed_by_id(
        shown_workspaces.iter().map(workspace),
        shown_windows
            .iter()
            .map(|placed| window(placed, &firefox_window_tabs)),
    );
    let unpaired_terminals_shown = WindowAgentsConfig {
        kitty: TerminalAgentUse::Disabled,
        wezterm: TerminalAgentUse::Disabled,
        pty_shells: TerminalAgentUse::Disabled,
    };
    let snapshot = Snapshot::derive(
        &compositor,
        window_processes,
        shell_reports,
        &firefox_window_tabs::reported_tabs(&firefox_window_tabs),
        &unpaired_terminals_shown,
    );
    let mut output_windows = OutputWindows::default();
    let _ = output_windows
        .update_preference(WindowPreferenceMessage::RowLayoutLoaded(window_row_layout));
    ShowcasedDesktopSession {
        output_windows,
        compositor,
        snapshot,
        icon_catalog: shown_windows
            .iter()
            .map(|placed| bundled_app_icon(placed.app_id))
            .collect(),
        desktop_entries: DesktopEntries::default(),
        favicons: firefox_window_tabs::bundled_favicons(&firefox_window_tabs),
        audio_graph: LatestSourceValue::default(),
        camera_holders: LatestSourceValue::default(),
    }
}

fn workspace(named: &NamedWorkspace) -> CompositorWorkspace {
    CompositorWorkspace {
        index: named.index,
        name: WorkspaceName::Named(named.name.to_owned()),
        output: WorkspaceOutput::Assigned(SHOWCASE_OUTPUT.to_owned()),
        activity: if named.id == CODING_WORKSPACE {
            WorkspaceActivity::Focused
        } else {
            WorkspaceActivity::Inactive
        },
        active_window: WorkspaceActiveWindow::Window(named.active_window),
        ..unnamed_compositor_workspace(named.id)
    }
}

fn window(placed: &PlacedWindow, firefox_window_tabs: &[FirefoxWindowTab]) -> CompositorWindow {
    let unplaced = unplaced_compositor_window(placed.id);
    CompositorWindow {
        title: WindowTitle::Titled(firefox_window_tabs::marked_window_title(
            placed,
            firefox_window_tabs,
        )),
        app_id: WindowAppId::Reported(placed.app_id.to_owned()),
        pid: WindowPid::Reported(placed.pid),
        workspace: WindowWorkspace::OnWorkspace(placed.workspace),
        focus: if placed.id == TERMINAL_WINDOW {
            WindowFocus::Focused
        } else {
            WindowFocus::Unfocused
        },
        layout: CompositorWindowLayout {
            scrolling_position: ScrollingPosition::Tile {
                column: placed.column,
                tile: 1,
            },
            tile_size: (800.0, 900.0),
            window_size: (800, 900),
            ..unplaced.layout
        },
        ..unplaced
    }
}
