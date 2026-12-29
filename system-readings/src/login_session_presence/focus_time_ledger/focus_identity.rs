use std::{iter::successors, path::PathBuf};

use procfs::process::Process as Proc;
use sottomano_app_integration::{
    browser::firefox::firefox_tabs::{FirefoxTab, FirefoxTabs, PageSite},
    project_directory::repository_root,
};
use sottomano_bus_contract::browser_page_reports::BrowsingPrivacy;
use sottomano_compositor_model::{
    compositor_ids::WindowId,
    compositor_window_facts::{WindowAppId, WindowPid, WindowTitle},
    compositor_window_state::CompositorWindowState,
};
use sottomano_system_ids::ProcessId;

use super::focus_units::FocusUnit;
use crate::desktop_windows_apps::terminal_pairing::WindowProcesses;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusIdentity {
    pub window: WindowId,
    pub title: WindowTitle,
    pub app_id: String,
    pub probe_target: ProjectProbeTarget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectProbeTarget {
    Process(ProcessId),
    Site(String),
    Unreported,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FocusProject {
    Repository(PathBuf),
    Site(String),
    OutsideRepository,
}

impl FocusIdentity {
    #[must_use]
    pub fn focused_window_identity(
        compositor: &CompositorWindowState,
        processes: &WindowProcesses,
        firefox_tabs: &FirefoxTabs,
    ) -> Option<Self> {
        let window = compositor.focused_window()?;
        let WindowAppId::Reported(app_id) = &window.app_id else {
            return None;
        };
        Some(Self {
            window: window.id,
            title: window.title.clone(),
            app_id: app_id.clone(),
            probe_target: match firefox_tabs.shown_in(window) {
                Some(FirefoxTab {
                    privacy: BrowsingPrivacy::Regular,
                    site: PageSite::Hosted(host),
                    ..
                }) => ProjectProbeTarget::Site(host.clone()),
                Some(_) | None => match processes.shown_in(window.id) {
                    Some(shell) => ProjectProbeTarget::Process(shell),
                    None => match window.pid {
                        WindowPid::Reported(pid) => ProjectProbeTarget::Process(pid),
                        WindowPid::Unreported => ProjectProbeTarget::Unreported,
                    },
                },
            },
        })
    }

    #[must_use]
    pub fn probed(self) -> Focused {
        Focused {
            window: self.window,
            project: match self.probe_target {
                ProjectProbeTarget::Process(pid) => probe_project(pid),
                ProjectProbeTarget::Site(host) => FocusProject::Site(host),
                ProjectProbeTarget::Unreported => FocusProject::OutsideRepository,
            },
            app_id: self.app_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Focused {
    pub window: WindowId,
    pub app_id: String,
    pub project: FocusProject,
}

impl Focused {
    pub(super) fn units(&self) -> Vec<FocusUnit> {
        let app_unit = FocusUnit::App(self.app_id.clone());
        match &self.project {
            FocusProject::Repository(root) => vec![app_unit, FocusUnit::Project(root.clone())],
            FocusProject::Site(host) => vec![app_unit, FocusUnit::Site(host.clone())],
            FocusProject::OutsideRepository => vec![app_unit],
        }
    }
}

fn probe_project(pid: ProcessId) -> FocusProject {
    leaf_repository(pid).map_or(FocusProject::OutsideRepository, FocusProject::Repository)
}

fn leaf_repository(pid: ProcessId) -> Option<PathBuf> {
    let leaf = successors(readable_process(pid), |process| {
        readable_process(only_child(process)?)
    })
    .last()?;
    let leaf_directory = leaf
        .cwd()
        .inspect_err(|cwd_failure| {
            tracing::debug!(pid = %leaf.pid, error = %cwd_failure, "focus project: working directory unreadable");
        })
        .ok()?;
    repository_root(&leaf_directory)
}

fn readable_process(pid: ProcessId) -> Option<Proc> {
    Proc::try_from(pid)
        .inspect_err(|proc_failure| {
            tracing::debug!(%pid, error = %proc_failure, "focus project: process unreadable");
        })
        .ok()
}

fn only_child(process: &Proc) -> Option<ProcessId> {
    let children = process
        .task_main_thread()
        .and_then(|main_thread| main_thread.children())
        .inspect_err(|children_failure| {
            tracing::debug!(pid = %process.pid, error = %children_failure, "focus project: children unreadable");
        })
        .ok()?;
    match children.as_slice() {
        [child] => Some(ProcessId::try_from(*child).expect("the kernel lists positive child ids")),
        _ => None,
    }
}
