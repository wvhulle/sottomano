use std::time::Duration;

use iced::{Task, task};
use sottomano_system_readings::desktop_windows_apps::{
    configured_workspace_order::ConfiguredWorkspaces, workspace_window_snapshot,
};
use tokio::time::sleep;

use super::empty_workspace_folding::{EmptyWorkspaceFolding, EmptyWorkspaces, RevealFoldTimer};
use crate::background_runtime::{
    background_work::logged_failure_task,
    sqlite_singleton_flag,
    sqlite_singleton_flag::{SingletonFlag, SingletonFlagState},
};

const REVEAL_FOLD_DELAY: Duration = Duration::from_millis(1500);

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

impl ConfiguredWorkspaceOrder {
    #[must_use]
    pub fn read_order(&self) -> Option<&ConfiguredWorkspaces> {
        match self {
            Self::Read(configured) => Some(configured),
            Self::Unread => None,
        }
    }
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
    reveal_fold_timer: RevealFoldCountdown,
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
    ) -> Task<WorkspaceSwitcherMessage> {
        match self
            .empty_workspace_folding
            .observe_workspace_switch(compositor)
        {
            RevealFoldTimer::Keep => Task::none(),
            RevealFoldTimer::Stop => {
                self.reveal_fold_timer = RevealFoldCountdown::Stopped;
                Task::none()
            }
            RevealFoldTimer::Restart => {
                let (timer, handle) = Task::future(sleep(REVEAL_FOLD_DELAY))
                    .map(|()| WorkspaceSwitcherMessage::FoldTemporaryReveal)
                    .abortable();
                self.reveal_fold_timer = RevealFoldCountdown::Running {
                    _timer: handle.abort_on_drop(),
                };
                timer
            }
        }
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
                tracing::warn!("compositor config: {reason}");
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
            WorkspaceSwitcherMessage::FoldTemporaryReveal => {
                self.empty_workspace_folding.fold_temporary_reveal();
                self.reveal_fold_timer = RevealFoldCountdown::Stopped;
                Task::none()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        EmptyWorkspaces, WorkspaceSwitcher, WorkspaceSwitcherMessage, WorkspacesPlacement,
    };

    #[test]
    fn a_loaded_placement_reads_back_unchanged() {
        let mut workspace_switcher = WorkspaceSwitcher::default();
        let _ = workspace_switcher.update(WorkspaceSwitcherMessage::PlacementLoaded(
            WorkspacesPlacement::BottomPanel,
        ));
        assert_eq!(
            workspace_switcher.placement,
            WorkspacesPlacement::BottomPanel
        );
    }

    #[test]
    fn revealing_empty_workspaces_leaves_auto_collapse_on() {
        let mut workspace_switcher = WorkspaceSwitcher::default();
        let _ = workspace_switcher.update(WorkspaceSwitcherMessage::ToggleTemporaryReveal);
        assert_eq!(
            workspace_switcher.empty_workspace_folding.mode,
            EmptyWorkspaces::Folded
        );
    }

    #[test]
    fn a_loaded_empty_workspaces_mode_reads_back_unchanged() {
        let mut workspace_switcher = WorkspaceSwitcher::default();
        let _ = workspace_switcher.update(WorkspaceSwitcherMessage::EmptyWorkspacesLoaded(
            EmptyWorkspaces::Shown,
        ));
        assert_eq!(
            workspace_switcher.empty_workspace_folding.mode,
            EmptyWorkspaces::Shown
        );
    }
}
