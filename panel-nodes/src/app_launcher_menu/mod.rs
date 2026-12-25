use sottomano_compositor_model::compositor_ids::WindowId;
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::hover_card_body::SectionBody,
};
use sottomano_system_readings::{
    ShellSource, desktop_windows_apps::desktop_entry_app_catalog::OpenAppWindows,
};
pub mod app_ranking;
mod launch_usage;
pub mod launcher_options;
mod sqlite_app_launches;

use iced::Task;
use sottomano_compositor_model::compositor_requests::CompositorRequest;
pub use sottomano_surfaces::menu_handles::node_key::AppLauncherSubmenu;
use sottomano_surfaces::{
    background_runtime::{
        background_work::logged_failure_task, sqlite_singleton_flag,
        terminal_command::TerminalCommand,
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
};
use sottomano_system_readings::desktop_windows_apps::{
    app_launch_history::LaunchTracker,
    desktop_entry_app_catalog::{AppCategory, AppDescription, LaunchSurface, LaunchableApp},
};
use sottomano_toml_config::Config;

use self::{
    app_ranking::{AppLaunchUsage, FrequentAppScope, apps_shown_in_category, frequent_apps_shown},
    launcher_options::{CategoryAppOrder, OpenAppListing},
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum InspectedApp {
    #[default]
    Nothing,
    App(String),
}

#[derive(Debug, Clone)]
pub enum AppLauncherMessage {
    InspectApp(String),
    Launch(String),
    JumpToWindow(WindowId),
    ToggleHideOpenApps,
    ToggleSortByUsage,
    HideOpenAppsLoaded(OpenAppListing),
    SortByUsageLoaded(CategoryAppOrder),
}

pub enum Action {
    Run(Task<AppLauncherMessage>),
    SendAndDismissMenu(CompositorRequest),
}

pub struct AppCategoryGroup {
    pub category: AppCategory,
    pub shown_apps: Vec<LaunchableApp>,
}

pub struct AppLauncherMenu {
    catalog: Vec<LaunchableApp>,
    launch_tracker: LaunchTracker,
    pub usage: AppLaunchUsage,
    pub open_app_listing: OpenAppListing,
    pub category_app_order: CategoryAppOrder,
    pub category_groups: Vec<AppCategoryGroup>,
    pub inspected_app: InspectedApp,
}

impl Default for AppLauncherMenu {
    fn default() -> Self {
        Self {
            catalog: Vec::new(),
            launch_tracker: LaunchTracker::default(),
            usage: AppLaunchUsage::default(),
            open_app_listing: OpenAppListing::Listed,
            category_app_order: CategoryAppOrder::Alphabetical,
            category_groups: [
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
            ]
            .into_iter()
            .map(|category| AppCategoryGroup {
                category,
                shown_apps: Vec::new(),
            })
            .collect(),
            inspected_app: InspectedApp::Nothing,
        }
    }
}

fn launch_request(app: &LaunchableApp, config: &Config) -> CompositorRequest {
    let launch = app.launch.clone();
    match app.launch_surface {
        LaunchSurface::Terminal => TerminalCommand::running(config, launch).into(),
        LaunchSurface::Graphical => CompositorRequest::Spawn(launch),
    }
}

pub struct ShownDesktopEntry<'launcher> {
    app: &'launcher LaunchableApp,
    open_windows: AppWindowsShown<'launcher>,
}

enum AppWindowsShown<'launcher> {
    Open(&'launcher OpenAppWindows),
    NoneOpen,
}

impl ShellSource for ShownDesktopEntry<'_> {}

fn desktop_entry_body(
    shown: &ShownDesktopEntry<'_>,
    _config: &Config,
    _clock: Clock,
) -> SectionBody {
    let app = shown.app;
    let description_row = match &app.description {
        AppDescription::Described(description) => {
            vec![LabeledValue::new("Description", description.clone())]
        }
        AppDescription::Undescribed => Vec::new(),
    };
    let open_windows_row = match shown.open_windows {
        AppWindowsShown::Open(open_windows) => vec![LabeledValue::new(
            "Open windows",
            open_windows.window_count.to_string(),
        )],
        AppWindowsShown::NoneOpen => Vec::new(),
    };
    let terminal_row = match app.launch_surface {
        LaunchSurface::Terminal => vec![LabeledValue::new("Runs in", "a terminal".to_owned())],
        LaunchSurface::Graphical => Vec::new(),
    };
    SectionBody::from(dictionary_table(
        [LabeledValue::new("App", app.name.clone())]
            .into_iter()
            .chain(description_row)
            .chain(open_windows_row)
            .chain(terminal_row),
    ))
}

impl AppLauncherMenu {
    pub fn load() -> Task<AppLauncherMessage> {
        Task::batch([
            Task::perform(
                sqlite_singleton_flag::load(OpenAppListing::Listed),
                AppLauncherMessage::HideOpenAppsLoaded,
            ),
            Task::perform(
                sqlite_singleton_flag::load(CategoryAppOrder::Alphabetical),
                AppLauncherMessage::SortByUsageLoaded,
            ),
        ])
    }

    pub fn forget_inspected_app(&mut self) {
        self.inspected_app = InspectedApp::Nothing;
    }

    pub fn adopt_catalog(&mut self, catalog: Vec<LaunchableApp>) {
        self.catalog = catalog;
        self.rebuild_category_groups();
    }

    pub fn adopt_usage(&mut self, usage: AppLaunchUsage) {
        self.usage = usage;
        self.rebuild_category_groups();
    }

    #[must_use]
    pub fn catalog_app_ids(&self) -> Vec<String> {
        self.catalog.iter().map(|app| app.app_id.clone()).collect()
    }

    fn rebuild_category_groups(&mut self) {
        for group in &mut self.category_groups {
            group.shown_apps = apps_shown_in_category(
                &self.catalog,
                group.category,
                self.category_app_order,
                &self.usage.most_used_app_ids,
            );
        }
    }

    #[must_use]
    pub fn app_hover_card(&self, app_id: &str, config: &Config, clock: Clock) -> Vec<Section> {
        let Some(app) = self.catalog.iter().find(|app| app.app_id == app_id) else {
            return Vec::new();
        };
        let shown_entry = ShownDesktopEntry {
            app,
            open_windows: match self.usage.open_windows.get(app_id) {
                Some(open_windows) => AppWindowsShown::Open(open_windows),
                None => AppWindowsShown::NoneOpen,
            },
        };
        vec![Section::shell(
            "Desktop entry",
            &shown_entry,
            config,
            clock,
            desktop_entry_body,
        )]
    }

    pub fn update(&mut self, message: AppLauncherMessage, config: &Config) -> Action {
        match message {
            AppLauncherMessage::InspectApp(app_id) => {
                self.inspected_app = InspectedApp::App(app_id);
                Action::Run(Task::none())
            }
            AppLauncherMessage::Launch(app_id) => self
                .catalog
                .iter()
                .find(|app| app.app_id == app_id)
                .map_or(Action::Run(Task::none()), |app| {
                    Action::SendAndDismissMenu(launch_request(app, config))
                }),
            AppLauncherMessage::JumpToWindow(window) => {
                Action::SendAndDismissMenu(CompositorRequest::FocusWindow(window))
            }
            AppLauncherMessage::ToggleHideOpenApps => {
                self.open_app_listing = self.open_app_listing.toggled();
                Action::Run(logged_failure_task(
                    "singleton flag: save".to_owned(),
                    sqlite_singleton_flag::save(self.open_app_listing),
                ))
            }
            AppLauncherMessage::ToggleSortByUsage => {
                self.category_app_order = self.category_app_order.toggled();
                self.rebuild_category_groups();
                Action::Run(logged_failure_task(
                    "singleton flag: save".to_owned(),
                    sqlite_singleton_flag::save(self.category_app_order),
                ))
            }
            AppLauncherMessage::HideOpenAppsLoaded(open_app_listing) => {
                self.open_app_listing = open_app_listing;
                Action::Run(Task::none())
            }
            AppLauncherMessage::SortByUsageLoaded(category_app_order) => {
                self.category_app_order = category_app_order;
                self.rebuild_category_groups();
                Action::Run(Task::none())
            }
        }
    }

    #[must_use]
    pub fn frequent_scope(&self, output: &str) -> FrequentAppScope {
        self.usage
            .frequent_by_output
            .get(output)
            .map_or(FrequentAppScope::ThisWorkspace, |frequent| frequent.scope)
    }

    pub fn frequent_apps_on(
        &self,
        output: &str,
        maximum_frequent_apps: usize,
    ) -> impl Iterator<Item = &LaunchableApp> {
        let frequent_apps = self
            .usage
            .frequent_by_output
            .get(output)
            .map_or(&[][..], |frequent| frequent.apps.as_slice());
        frequent_apps_shown(frequent_apps, self.open_app_listing, maximum_frequent_apps)
    }
}
