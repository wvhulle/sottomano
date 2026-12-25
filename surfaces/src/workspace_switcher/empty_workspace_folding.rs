use std::collections::HashMap;

use sottomano_compositor_model::{
    compositor_ids::WorkspaceId, compositor_window_facts::WorkspaceActivity,
};
use sottomano_system_readings::desktop_windows_apps::workspace_window_snapshot;

use super::WorkspacesMessage;
use crate::{
    background_runtime::sqlite_singleton_flag::{SingletonFlag, SingletonFlagState},
    hover_cards::{Gesture, MouseGesture, PressAction},
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EmptyWorkspaces {
    #[default]
    Folded,
    Shown,
}

impl EmptyWorkspaces {
    #[must_use]
    pub fn toggled(self) -> Self {
        match self {
            EmptyWorkspaces::Folded => EmptyWorkspaces::Shown,
            EmptyWorkspaces::Shown => EmptyWorkspaces::Folded,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkspaceSwitch {
    Unchanged,
    StepToOccupied,
    StepToEmpty,
    Jump,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum EmptyWorkspaceReveal {
    #[default]
    Hidden,
    TemporarilyRevealed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevealFoldTimer {
    Restart,
    Keep,
    Stop,
}

pub struct ObservedSwitch {
    pub fold_timer: RevealFoldTimer,
    pub stepped_outputs: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct EmptyWorkspaceFolding {
    pub mode: EmptyWorkspaces,
    pub(super) reveal: EmptyWorkspaceReveal,
    active_workspace_by_output: HashMap<String, WorkspaceId>,
}

impl EmptyWorkspaceFolding {
    #[must_use]
    pub fn toggle_gesture(&self) -> Gesture<WorkspacesMessage> {
        let does = match self.reveal {
            EmptyWorkspaceReveal::TemporarilyRevealed => "hide the empty workspaces",
            EmptyWorkspaceReveal::Hidden => {
                "show the empty workspaces until the next workspace switch"
            }
        };
        Gesture::new(
            MouseGesture::LeftClick,
            does,
            WorkspacesMessage::ToggleEmptyWorkspaces,
        )
    }

    #[must_use]
    pub fn press_actions(&self) -> Vec<PressAction> {
        vec![PressAction::from(&self.toggle_gesture())]
    }

    #[must_use]
    pub fn new(mode: EmptyWorkspaces) -> Self {
        Self {
            mode,
            ..Self::default()
        }
    }

    pub fn toggle_mode(&mut self) {
        self.adopt_mode(self.mode.toggled());
    }

    pub fn toggle_temporary_reveal(&mut self) {
        self.reveal = match (self.mode, self.reveal) {
            (EmptyWorkspaces::Folded, EmptyWorkspaceReveal::Hidden) => {
                EmptyWorkspaceReveal::TemporarilyRevealed
            }
            (EmptyWorkspaces::Folded, EmptyWorkspaceReveal::TemporarilyRevealed)
            | (EmptyWorkspaces::Shown, _) => EmptyWorkspaceReveal::Hidden,
        };
    }

    pub fn adopt_mode(&mut self, mode: EmptyWorkspaces) {
        self.mode = mode;
        self.reveal = EmptyWorkspaceReveal::Hidden;
    }

    pub fn observe_workspace_switch(
        &mut self,
        compositor: &workspace_window_snapshot::Snapshot,
    ) -> ObservedSwitch {
        let active_workspace_by_output: HashMap<String, WorkspaceId> = compositor
            .active_workspace_ids_by_output()
            .map(|active| (active.output.to_owned(), active.workspace_id))
            .collect();
        let stepped_outputs = active_workspace_by_output
            .iter()
            .filter(|(output, workspace_id)| {
                self.active_workspace_by_output
                    .get(*output)
                    .is_some_and(|previous_workspace_id| previous_workspace_id != *workspace_id)
            })
            .map(|(output, _)| output.clone())
            .collect();
        let workspace_switch = active_workspace_by_output
            .iter()
            .filter(|(output, workspace_id)| {
                self.active_workspace_by_output.get(*output) != Some(workspace_id)
            })
            .map(
                |(output, workspace_id)| match self.active_workspace_by_output.get(output) {
                    Some(&previous_workspace_id) => {
                        classify_switch(compositor, output, previous_workspace_id, *workspace_id)
                    }
                    None => WorkspaceSwitch::Jump,
                },
            )
            .fold(WorkspaceSwitch::Unchanged, |combined, switch| {
                match (combined, switch) {
                    (WorkspaceSwitch::Jump, _) | (_, WorkspaceSwitch::Jump) => {
                        WorkspaceSwitch::Jump
                    }
                    (WorkspaceSwitch::Unchanged, other) | (other, WorkspaceSwitch::Unchanged) => {
                        other
                    }
                    (WorkspaceSwitch::StepToEmpty, _) | (_, WorkspaceSwitch::StepToEmpty) => {
                        WorkspaceSwitch::StepToEmpty
                    }
                    (WorkspaceSwitch::StepToOccupied, WorkspaceSwitch::StepToOccupied) => {
                        WorkspaceSwitch::StepToOccupied
                    }
                }
            });
        self.active_workspace_by_output = active_workspace_by_output;
        ObservedSwitch {
            fold_timer: self.apply_switch(workspace_switch),
            stepped_outputs,
        }
    }

    fn apply_switch(&mut self, workspace_switch: WorkspaceSwitch) -> RevealFoldTimer {
        if self.mode == EmptyWorkspaces::Shown {
            return RevealFoldTimer::Stop;
        }
        match (workspace_switch, self.reveal) {
            (WorkspaceSwitch::StepToEmpty, _)
            | (WorkspaceSwitch::StepToOccupied, EmptyWorkspaceReveal::TemporarilyRevealed) => {
                self.reveal = EmptyWorkspaceReveal::TemporarilyRevealed;
                RevealFoldTimer::Restart
            }
            (WorkspaceSwitch::Unchanged, _)
            | (WorkspaceSwitch::StepToOccupied, EmptyWorkspaceReveal::Hidden) => {
                RevealFoldTimer::Keep
            }
            (WorkspaceSwitch::Jump, _) => {
                self.reveal = EmptyWorkspaceReveal::Hidden;
                RevealFoldTimer::Stop
            }
        }
    }

    pub fn fold_temporary_reveal(&mut self) {
        self.reveal = EmptyWorkspaceReveal::Hidden;
    }

    fn workspace_visibility(
        &self,
        compositor: &workspace_window_snapshot::Snapshot,
        workspace: &workspace_window_snapshot::WorkspaceIndicator,
    ) -> WorkspaceVisibility {
        if self.mode == EmptyWorkspaces::Folded
            && self.reveal == EmptyWorkspaceReveal::Hidden
            && workspace_usage(compositor, workspace) == WorkspaceUsage::Unused
        {
            WorkspaceVisibility::Hidden
        } else {
            WorkspaceVisibility::Shown
        }
    }
}

fn classify_switch(
    compositor: &workspace_window_snapshot::Snapshot,
    output: &str,
    previous_workspace_id: WorkspaceId,
    workspace_id: WorkspaceId,
) -> WorkspaceSwitch {
    let workspaces = compositor.workspaces_for_output(output);
    let position_of = |searched_id: WorkspaceId| {
        workspaces
            .iter()
            .position(|workspace| workspace.id == searched_id)
    };
    let Some(position) = position_of(workspace_id) else {
        return WorkspaceSwitch::Jump;
    };
    let is_step = match position_of(previous_workspace_id) {
        Some(previous_position) => previous_position.abs_diff(position) == 1,
        None => true,
    };
    if !is_step {
        WorkspaceSwitch::Jump
    } else if compositor.windows_on_workspace(workspace_id).is_empty() {
        WorkspaceSwitch::StepToEmpty
    } else {
        WorkspaceSwitch::StepToOccupied
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WorkspaceUsage {
    InUse,
    Unused,
}

pub(super) fn workspace_usage(
    compositor: &workspace_window_snapshot::Snapshot,
    workspace: &workspace_window_snapshot::WorkspaceIndicator,
) -> WorkspaceUsage {
    if workspace.activity != WorkspaceActivity::Inactive
        || !compositor.windows_on_workspace(workspace.id).is_empty()
    {
        WorkspaceUsage::InUse
    } else {
        WorkspaceUsage::Unused
    }
}

#[must_use]
pub fn shown_workspaces<'snapshot>(
    compositor: &'snapshot workspace_window_snapshot::Snapshot,
    output: &str,
    folding: &EmptyWorkspaceFolding,
) -> Vec<&'snapshot workspace_window_snapshot::WorkspaceIndicator> {
    compositor
        .workspaces_for_output(output)
        .iter()
        .filter(|workspace| {
            folding.workspace_visibility(compositor, workspace) == WorkspaceVisibility::Shown
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkspaceVisibility {
    Hidden,
    Shown,
}

impl SingletonFlagState for EmptyWorkspaces {
    const STORED_FLAG: SingletonFlag = SingletonFlag::AutoCollapseWorkspaces;
    const STORED_AS_SET: Self = EmptyWorkspaces::Folded;
    const STORED_AS_CLEARED: Self = EmptyWorkspaces::Shown;
}
