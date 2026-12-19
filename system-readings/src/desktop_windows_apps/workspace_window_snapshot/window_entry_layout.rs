use std::cmp::Ordering;

use sottomano_app_integration::{
    browser::firefox::{
        firefox_window::{FirefoxWindow, NotFirefoxWindow},
        page_reports::BrowserPageReports,
    },
    terminal::{WindowProcesses, shell_label::ShellReports},
    window_caption::{IconCandidate, WindowCaption, WindowGroupKey},
};
use sottomano_compositor_model::{
    compositor_window_facts::{
        ScrollingPosition, TileViewPosition, Urgency, WindowAppId, WindowFocus, WindowPid,
        WindowTiling, WindowTitle,
    },
    compositor_window_state::{CompositorWindow, CompositorWindowLayout},
};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum WorkspacePlacement {
    ScrollingTile {
        column: usize,
        tile: usize,
    },
    ScreenPosition {
        horizontal: f64,
        vertical: f64,
    },
    #[default]
    Unplaced,
}

impl From<&CompositorWindowLayout> for WorkspacePlacement {
    fn from(layout: &CompositorWindowLayout) -> Self {
        match (layout.scrolling_position, layout.tile_position_in_view) {
            (ScrollingPosition::Tile { column, tile }, _) => {
                WorkspacePlacement::ScrollingTile { column, tile }
            }
            (
                ScrollingPosition::OutsideScrolling,
                TileViewPosition::InView {
                    horizontal,
                    vertical,
                },
            ) => WorkspacePlacement::ScreenPosition {
                horizontal,
                vertical,
            },
            (ScrollingPosition::OutsideScrolling, TileViewPosition::OutsideView) => {
                WorkspacePlacement::Unplaced
            }
        }
    }
}

impl WorkspacePlacement {
    fn reading_rank(self) -> u8 {
        match self {
            WorkspacePlacement::ScrollingTile { .. } => 0,
            WorkspacePlacement::ScreenPosition { .. } => 1,
            WorkspacePlacement::Unplaced => 2,
        }
    }

    pub(super) fn compare_reading_order(&self, other: &Self) -> Ordering {
        match (self, other) {
            (
                WorkspacePlacement::ScrollingTile {
                    column: left_column,
                    tile: left_tile,
                },
                WorkspacePlacement::ScrollingTile {
                    column: right_column,
                    tile: right_tile,
                },
            ) => (left_column, left_tile).cmp(&(right_column, right_tile)),
            (
                WorkspacePlacement::ScreenPosition {
                    horizontal: left_horizontal,
                    vertical: left_vertical,
                },
                WorkspacePlacement::ScreenPosition {
                    horizontal: right_horizontal,
                    vertical: right_vertical,
                },
            ) => left_horizontal
                .total_cmp(right_horizontal)
                .then_with(|| left_vertical.total_cmp(right_vertical)),
            _ => self.reading_rank().cmp(&other.reading_rank()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct WinLayout {
    pub placement: WorkspacePlacement,
    pub tile_size: (f64, f64),
    pub tiling: WindowTiling,
}

impl WinLayout {
    #[must_use]
    pub fn column(&self) -> Option<usize> {
        match self.placement {
            WorkspacePlacement::ScrollingTile { column, .. } => Some(column),
            WorkspacePlacement::ScreenPosition { .. } | WorkspacePlacement::Unplaced => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct WinEntry {
    pub id: u64,
    pub app_id: WindowAppId,
    pub pid: WindowPid,
    pub focus: WindowFocus,
    pub urgency: Urgency,
    pub layout: WinLayout,
    pub caption: WindowCaption,
}

impl WinEntry {
    #[must_use]
    pub fn icon_candidates(&self) -> Vec<IconCandidate> {
        self.caption.icon_candidates(&self.app_id)
    }

    #[must_use]
    pub fn group_key(&self) -> Option<WindowGroupKey<'_>> {
        self.caption.window_group_key(&self.app_id)
    }
}

fn firefox_caption(
    firefox_window: &FirefoxWindow<'_>,
    page_reports: &BrowserPageReports,
) -> WindowCaption {
    match page_reports.shown_in_window(
        firefox_window.browser_pid,
        firefox_window.title_brands,
        firefox_window.title,
    ) {
        Some(reported_page) => {
            WindowCaption::reported_firefox_page(firefox_window.app_id, reported_page.clone())
        }
        None => WindowCaption::titled_window(
            &firefox_window.as_ref().app_id,
            &WindowTitle::Titled(firefox_window.title.title().to_owned()),
        ),
    }
}

pub(super) fn win_entry(
    window: &CompositorWindow,
    processes: &WindowProcesses,
    shell_reports: &ShellReports,
    page_reports: &BrowserPageReports,
) -> WinEntry {
    let terminal_label = processes
        .shown_in(window.id)
        .and_then(|shell_pid| shell_reports.terminal_label(shell_pid));
    let caption = match terminal_label {
        Some(terminal_label) => WindowCaption::from(terminal_label),
        None => match FirefoxWindow::try_from(window) {
            Ok(firefox_window) => firefox_caption(&firefox_window, page_reports),
            Err(
                NotFirefoxWindow::OtherApp | NotFirefoxWindow::Pidless | NotFirefoxWindow::Untitled,
            ) => WindowCaption::titled_window(&window.app_id, &window.title),
        },
    };
    WinEntry {
        id: window.id,
        app_id: window.app_id.clone(),
        pid: window.pid,
        focus: window.focus,
        urgency: window.urgency,
        caption,
        layout: WinLayout {
            placement: WorkspacePlacement::from(&window.layout),
            tile_size: window.layout.tile_size,
            tiling: window.tiling,
        },
    }
}
