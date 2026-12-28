use std::{cmp::Reverse, collections::HashMap};

use sottomano_system_readings::desktop_windows_apps::desktop_entry_app_catalog::{
    LaunchableApp, OpenAppWindows,
};

use crate::settings_menu::launcher_settings_group::launcher_options::{
    CategoryAppOrder, OpenAppListing,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceWindowPresence {
    Open,
    Absent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrequentApp {
    pub app: LaunchableApp,
    pub window_presence: WorkspaceWindowPresence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrequentAppScope {
    ThisWorkspace,
    AllWorkspaces,
}

impl FrequentAppScope {
    #[must_use]
    pub const fn submenu_title(self) -> &'static str {
        match self {
            FrequentAppScope::ThisWorkspace => "Frequently launched on this workspace",
            FrequentAppScope::AllWorkspaces => "Frequently launched",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputFrequentApps {
    pub scope: FrequentAppScope,
    pub apps: Vec<FrequentApp>,
}

#[derive(Debug, Clone, Default)]
pub struct AppLaunchUsage {
    pub frequent_by_output: HashMap<String, OutputFrequentApps>,
    pub most_used_app_ids: Vec<String>,
    pub open_windows: HashMap<String, OpenAppWindows>,
}

pub(super) fn apps_in_order<'apps>(
    apps: impl Iterator<Item = &'apps LaunchableApp>,
    app_order: CategoryAppOrder,
    most_used_app_ids: &[String],
) -> Vec<&'apps LaunchableApp> {
    let mut ordered_apps: Vec<&LaunchableApp> = apps.collect();
    if app_order == CategoryAppOrder::ByUsage {
        ordered_apps.sort_by_cached_key(|app| {
            Reverse(
                most_used_app_ids
                    .iter()
                    .rev()
                    .position(|app_id| *app_id == app.app_id),
            )
        });
    }
    ordered_apps
}

pub(super) fn frequent_apps_shown(
    frequent_apps: &[FrequentApp],
    open_app_listing: OpenAppListing,
    maximum_frequent_apps: usize,
) -> impl Iterator<Item = &LaunchableApp> {
    frequent_apps
        .iter()
        .filter(move |frequent| {
            !matches!(
                (open_app_listing, frequent.window_presence),
                (OpenAppListing::Hidden, WorkspaceWindowPresence::Open)
            )
        })
        .map(|frequent| &frequent.app)
        .take(maximum_frequent_apps)
}
