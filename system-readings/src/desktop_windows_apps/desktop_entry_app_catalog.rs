use std::{borrow::Cow, cmp::Reverse, collections::HashMap};

use freedesktop_desktop_entry::DesktopEntry;
use sottomano_compositor_model::{
    compositor_ids::WindowId, compositor_window_facts::WindowAppId,
    compositor_window_state::CompositorWindow,
};

use super::desktop_entries::DesktopEntries;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppCategory {
    Development,
    Education,
    Game,
    Graphics,
    Multimedia,
    Network,
    Office,
    Science,
    Settings,
    System,
    Utility,
    Other,
}

impl AppCategory {
    pub const ALL: [AppCategory; 12] = [
        AppCategory::Development,
        AppCategory::Education,
        AppCategory::Game,
        AppCategory::Graphics,
        AppCategory::Multimedia,
        AppCategory::Network,
        AppCategory::Office,
        AppCategory::Science,
        AppCategory::Settings,
        AppCategory::System,
        AppCategory::Utility,
        AppCategory::Other,
    ];

    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            AppCategory::Development => "Development",
            AppCategory::Education => "Education",
            AppCategory::Game => "Games",
            AppCategory::Graphics => "Graphics",
            AppCategory::Multimedia => "Multimedia",
            AppCategory::Network => "Internet",
            AppCategory::Office => "Office",
            AppCategory::Science => "Science",
            AppCategory::Settings => "Settings",
            AppCategory::System => "System",
            AppCategory::Utility => "Utilities",
            AppCategory::Other => "Other",
        }
    }

    #[must_use]
    pub const fn stored_name(self) -> &'static str {
        match self {
            AppCategory::Development => "development",
            AppCategory::Education => "education",
            AppCategory::Game => "game",
            AppCategory::Graphics => "graphics",
            AppCategory::Multimedia => "multimedia",
            AppCategory::Network => "network",
            AppCategory::Office => "office",
            AppCategory::Science => "science",
            AppCategory::Settings => "settings",
            AppCategory::System => "system",
            AppCategory::Utility => "utility",
            AppCategory::Other => "other",
        }
    }

    fn registered_main_category(declared: &str) -> Option<Self> {
        match declared {
            "AudioVideo" | "Audio" | "Video" => Some(AppCategory::Multimedia),
            "Development" => Some(AppCategory::Development),
            "Education" => Some(AppCategory::Education),
            "Game" => Some(AppCategory::Game),
            "Graphics" => Some(AppCategory::Graphics),
            "Network" => Some(AppCategory::Network),
            "Office" => Some(AppCategory::Office),
            "Science" => Some(AppCategory::Science),
            "Settings" => Some(AppCategory::Settings),
            "System" => Some(AppCategory::System),
            "Utility" => Some(AppCategory::Utility),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppDescription {
    Described(String),
    Undescribed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchSurface {
    Terminal,
    Graphical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchableApp {
    pub app_id: String,
    pub name: String,
    pub description: AppDescription,
    pub category: AppCategory,
    pub launch_command: Vec<String>,
    pub launch_surface: LaunchSurface,
}

impl LaunchableApp {
    pub(super) fn shown_on_desktops(
        entry: &DesktopEntry,
        current_desktops: &[String],
    ) -> Option<Self> {
        let lists_current_desktop = |listed_desktops: Vec<&str>| {
            listed_desktops.iter().any(|listed_desktop| {
                current_desktops
                    .iter()
                    .any(|current_desktop| current_desktop.eq_ignore_ascii_case(listed_desktop))
            })
        };
        let shown_on_current_desktops = !entry.no_display()
            && !entry.hidden()
            && entry
                .type_()
                .is_none_or(|entry_kind| entry_kind == "Application")
            && entry.only_show_in().is_none_or(lists_current_desktop)
            && !entry.not_show_in().is_some_and(lists_current_desktop);
        if !shown_on_current_desktops {
            return None;
        }
        let no_locales: &[&str] = &[];
        Some(Self {
            app_id: entry.id().to_owned(),
            name: entry
                .name(no_locales)
                .map_or_else(|| entry.id().to_owned(), Cow::into_owned),
            description: match entry.comment(no_locales) {
                Some(comment) => AppDescription::Described(comment.into_owned()),
                None => AppDescription::Undescribed,
            },
            category: entry
                .categories()
                .unwrap_or_default()
                .into_iter()
                .find_map(AppCategory::registered_main_category)
                .unwrap_or(AppCategory::Other),
            launch_command: entry
                .parse_exec()
                .inspect_err(|exec_failure| {
                    tracing::warn!(
                        "app catalog: invalid Exec in {}: {exec_failure}",
                        entry.id()
                    );
                })
                .ok()
                .filter(|command| !command.is_empty())?,
            launch_surface: if entry.terminal() {
                LaunchSurface::Terminal
            } else {
                LaunchSurface::Graphical
            },
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenAppWindows {
    pub latest_focused_window: WindowId,
    pub window_count: usize,
}

#[must_use]
pub fn open_windows_by_app<'window>(
    windows: impl IntoIterator<Item = &'window CompositorWindow>,
    entries: &DesktopEntries,
) -> HashMap<String, OpenAppWindows> {
    let mut windows_by_app: HashMap<String, Vec<&CompositorWindow>> = HashMap::new();
    for window in windows {
        let WindowAppId::Reported(app_id) = &window.app_id else {
            continue;
        };
        if let Some(app) = entries.launchable_app(app_id) {
            windows_by_app.entry(app.app_id).or_default().push(window);
        }
    }
    windows_by_app
        .into_iter()
        .filter_map(|(app_id, app_windows)| {
            let latest_window = app_windows
                .iter()
                .max_by_key(|window| (window.focused_at_monotonic, Reverse(window.id)))?;
            Some((
                app_id,
                OpenAppWindows {
                    latest_focused_window: latest_window.id,
                    window_count: app_windows.len(),
                },
            ))
        })
        .collect()
}
