use std::collections::HashSet;

use chrono::{DateTime, Utc};
use iced::Task;
use sottomano_compositor_model::{
    compositor_window_facts::WorkspaceName, compositor_window_state::CompositorWindowState,
};
use sottomano_system_readings::desktop_windows_apps::{
    app_launch_history::{Launch, LaunchScope, LaunchTracker},
    desktop_entries::DesktopEntries,
    desktop_entry_app_catalog::{LaunchableApp, open_windows_by_app},
    workspace_window_snapshot,
};

use super::{
    app_ranking::{
        AppLaunchUsage, FrequentApp, FrequentAppScope, OutputFrequentApps, WorkspaceWindowPresence,
    },
    sqlite_app_launches,
};

#[derive(Default)]
pub struct AppLaunches {
    pub launchable_apps: Vec<LaunchableApp>,
    pub usage: AppLaunchUsage,
    launch_tracker: LaunchTracker,
}

impl AppLaunches {
    pub fn load_launches(now: DateTime<Utc>) -> Task<Vec<Launch>> {
        Task::future(sqlite_app_launches::load(now))
    }

    pub fn adopt_launches(&mut self, launches: Vec<Launch>) {
        self.launch_tracker.load_from(launches);
    }

    pub fn observe_launches<Message: Send + 'static>(
        &mut self,
        compositor: &CompositorWindowState,
    ) -> Task<Message> {
        Task::batch(
            self.launch_tracker
                .observe(compositor)
                .into_iter()
                .map(|launch| Task::future(sqlite_app_launches::record(launch)).discard()),
        )
    }

    pub fn rank_launches(
        &mut self,
        compositor: &CompositorWindowState,
        snapshot: &workspace_window_snapshot::Snapshot,
        entries: &DesktopEntries,
        now: DateTime<Utc>,
    ) {
        let launchable_ranked = |scope: LaunchScope<'_>| -> Vec<LaunchableApp> {
            let mut listed_app_ids = HashSet::new();
            self.launch_tracker
                .rank(scope, now)
                .iter()
                .filter_map(|app_id| entries.launchable_app(app_id))
                .filter(|app| listed_app_ids.insert(app.app_id.clone()))
                .collect()
        };
        let frequent_by_output = snapshot
            .active_workspaces()
            .map(|active| {
                let (scope, launch_scope) = match active.name {
                    WorkspaceName::Named(workspace) => (
                        FrequentAppScope::ThisWorkspace,
                        LaunchScope::NamedWorkspace(workspace),
                    ),
                    WorkspaceName::Unnamed => {
                        (FrequentAppScope::AllWorkspaces, LaunchScope::EveryWorkspace)
                    }
                };
                let open_app_ids: HashSet<String> = snapshot
                    .open_app_ids(active.output)
                    .iter()
                    .filter_map(|app_id| entries.launchable_app(app_id))
                    .map(|app| app.app_id)
                    .collect();
                let apps = launchable_ranked(launch_scope)
                    .into_iter()
                    .map(|app| FrequentApp {
                        window_presence: if open_app_ids.contains(&app.app_id) {
                            WorkspaceWindowPresence::Open
                        } else {
                            WorkspaceWindowPresence::Absent
                        },
                        app,
                    })
                    .collect();
                (active.output.to_owned(), OutputFrequentApps { scope, apps })
            })
            .collect();
        self.usage = AppLaunchUsage {
            frequent_by_output,
            most_used_app_ids: launchable_ranked(LaunchScope::EveryWorkspace)
                .into_iter()
                .map(|app| app.app_id)
                .collect(),
            open_windows: open_windows_by_app(compositor.windows.values(), entries),
        };
    }
}
