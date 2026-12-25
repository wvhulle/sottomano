use std::{collections::HashMap, time::Duration};

use iced::{Task, task};
use sottomano_system_readings::desktop_windows_apps::{
    configured_workspace_order::ConfiguredWorkspaces,
    window_thumbnail_capture::{ThumbnailCaptureError, WindowThumbnail},
    workspace_window_snapshot,
};
use tokio::time::sleep;

use super::{
    captured_window_images::CapturedWindowImages,
    empty_workspace_folding::{
        EmptyWorkspaceFolding, EmptyWorkspaces, ObservedSwitch, RevealFoldTimer,
    },
};
use crate::background_runtime::{
    background_work::logged_failure_task,
    sqlite_singleton_flag,
    sqlite_singleton_flag::{SingletonFlag, SingletonFlagState},
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WorkspacesPlacement {
    #[default]
    Sidebar,
    BottomPanel,
}

impl WorkspacesPlacement {
    #[must_use]
    pub fn toggled(self) -> Self {
        match self {
            Self::Sidebar => Self::BottomPanel,
            Self::BottomPanel => Self::Sidebar,
        }
    }
}

impl SingletonFlagState for WorkspacesPlacement {
    const STORED_FLAG: SingletonFlag = SingletonFlag::WorkspacesInSidebar;
    const STORED_AS_SET: Self = WorkspacesPlacement::Sidebar;
    const STORED_AS_CLEARED: Self = WorkspacesPlacement::BottomPanel;
}

#[derive(Default)]
pub enum ConfiguredWorkspaceOrder {
    #[default]
    Unread,
    Read(ConfiguredWorkspaces),
}

#[derive(Debug)]
pub enum WorkspaceSwitcherMessage {
    PlacementLoaded(WorkspacesPlacement),
    EmptyWorkspacesLoaded(EmptyWorkspaces),
    ConfiguredOrderRead(Result<ConfiguredWorkspaces, String>),
    TogglePlacement,
    ToggleEmptyWorkspaces,
    ToggleTemporaryReveal,
    FoldTemporaryReveal,
    SwitchHoldElapsed(String),
    WindowThumbnailCaptured(Result<WindowThumbnail, ThumbnailCaptureError>),
}

#[derive(Default)]
enum RevealFoldCountdown {
    #[default]
    Stopped,
    Running {
        _timer: task::Handle,
    },
}

#[derive(Default)]
pub struct WorkspaceSwitcher {
    pub placement: WorkspacesPlacement,
    pub empty_workspace_folding: EmptyWorkspaceFolding,
    pub configured_order: ConfiguredWorkspaceOrder,
    pub captured_window_images: CapturedWindowImages,
    reveal_fold_timer: RevealFoldCountdown,
    pub switch_holds: HashMap<String, task::Handle>,
}

impl WorkspaceSwitcher {
    pub fn load() -> Task<WorkspaceSwitcherMessage> {
        Task::batch([
            Task::perform(
                sqlite_singleton_flag::load(WorkspacesPlacement::default()),
                WorkspaceSwitcherMessage::PlacementLoaded,
            ),
            Task::perform(
                sqlite_singleton_flag::load(EmptyWorkspaces::default()),
                WorkspaceSwitcherMessage::EmptyWorkspacesLoaded,
            ),
        ])
    }

    pub fn observe_workspace_switch(
        &mut self,
        compositor: &workspace_window_snapshot::Snapshot,
        stay_open_after_switch: Duration,
    ) -> Task<WorkspaceSwitcherMessage> {
        let ObservedSwitch {
            fold_timer,
            stepped_outputs,
        } = self
            .empty_workspace_folding
            .observe_workspace_switch(compositor);
        let fold_task = match fold_timer {
            RevealFoldTimer::Keep => Task::none(),
            RevealFoldTimer::Stop => {
                self.reveal_fold_timer = RevealFoldCountdown::Stopped;
                Task::none()
            }
            RevealFoldTimer::Restart => {
                let (timer, handle) = Task::future(sleep(stay_open_after_switch))
                    .map(|()| WorkspaceSwitcherMessage::FoldTemporaryReveal)
                    .abortable();
                self.reveal_fold_timer = RevealFoldCountdown::Running {
                    _timer: handle.abort_on_drop(),
                };
                timer
            }
        };
        let hold_tasks: Vec<Task<WorkspaceSwitcherMessage>> = stepped_outputs
            .into_iter()
            .map(|output| {
                let elapsed_output = output.clone();
                let (hold_elapsed, hold_timer) = Task::future(sleep(stay_open_after_switch))
                    .map(move |()| {
                        WorkspaceSwitcherMessage::SwitchHoldElapsed(elapsed_output.clone())
                    })
                    .abortable();
                self.switch_holds.insert(output, hold_timer.abort_on_drop());
                hold_elapsed
            })
            .collect();
        Task::batch(hold_tasks.into_iter().chain([fold_task]))
    }

    pub fn update(&mut self, message: WorkspaceSwitcherMessage) -> Task<WorkspaceSwitcherMessage> {
        match message {
            WorkspaceSwitcherMessage::PlacementLoaded(placement) => {
                self.placement = placement;
                Task::none()
            }
            WorkspaceSwitcherMessage::EmptyWorkspacesLoaded(empty_workspaces_mode) => {
                self.empty_workspace_folding
                    .adopt_mode(empty_workspaces_mode);
                self.reveal_fold_timer = RevealFoldCountdown::Stopped;
                Task::none()
            }
            WorkspaceSwitcherMessage::ConfiguredOrderRead(Ok(configured)) => {
                self.configured_order = ConfiguredWorkspaceOrder::Read(configured);
                Task::none()
            }
            WorkspaceSwitcherMessage::ConfiguredOrderRead(Err(reason)) => {
                tracing::warn!(%reason, "compositor config");
                Task::none()
            }
            WorkspaceSwitcherMessage::TogglePlacement => {
                self.placement = self.placement.toggled();
                logged_failure_task(
                    "singleton flag: save".to_owned(),
                    sqlite_singleton_flag::save(self.placement),
                )
            }
            WorkspaceSwitcherMessage::ToggleEmptyWorkspaces => {
                self.empty_workspace_folding.toggle_mode();
                self.reveal_fold_timer = RevealFoldCountdown::Stopped;
                logged_failure_task(
                    "singleton flag: save".to_owned(),
                    sqlite_singleton_flag::save(self.empty_workspace_folding.mode),
                )
            }
            WorkspaceSwitcherMessage::ToggleTemporaryReveal => {
                self.empty_workspace_folding.toggle_temporary_reveal();
                self.reveal_fold_timer = RevealFoldCountdown::Stopped;
                Task::none()
            }
            WorkspaceSwitcherMessage::SwitchHoldElapsed(output) => {
                self.switch_holds.remove(&output);
                Task::none()
            }
            WorkspaceSwitcherMessage::FoldTemporaryReveal => {
                self.empty_workspace_folding.fold_temporary_reveal();
                self.reveal_fold_timer = RevealFoldCountdown::Stopped;
                Task::none()
            }
            WorkspaceSwitcherMessage::WindowThumbnailCaptured(Ok(thumbnail)) => {
                self.captured_window_images.adopt(thumbnail);
                Task::none()
            }
            WorkspaceSwitcherMessage::WindowThumbnailCaptured(Err(capture_failure)) => {
                tracing::warn!(error = %capture_failure, "window thumbnails not captured");
                Task::none()
            }
        }
    }
}
