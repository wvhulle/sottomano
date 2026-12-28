use iced::Task;
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{ChildEvent, KeyedChildEvent, NodeAction},
        toggle_control::SwitchPosition,
    },
    setting_indicators::SettingMessage,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::logged_failure_task,
        sqlite_singleton_flag,
        sqlite_singleton_flag::{SingletonFlag, SingletonFlagState},
    },
    indicator_keys::launcher_setting_indicators::LauncherIndicatorKey,
};

use super::LauncherSettingsMessage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenAppListing {
    Hidden,
    Listed,
}

impl OpenAppListing {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            OpenAppListing::Hidden => OpenAppListing::Listed,
            OpenAppListing::Listed => OpenAppListing::Hidden,
        }
    }
}

impl SingletonFlagState for OpenAppListing {
    const STORED_FLAG: SingletonFlag = SingletonFlag::FrequentAppsHideOpen;
    const STORED_AS_SET: Self = OpenAppListing::Hidden;
    const STORED_AS_CLEARED: Self = OpenAppListing::Listed;
}

impl From<OpenAppListing> for SwitchPosition {
    fn from(open_app_listing: OpenAppListing) -> Self {
        match open_app_listing {
            OpenAppListing::Hidden => SwitchPosition::On,
            OpenAppListing::Listed => SwitchPosition::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoryAppOrder {
    ByUsage,
    Alphabetical,
}

impl CategoryAppOrder {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            CategoryAppOrder::ByUsage => CategoryAppOrder::Alphabetical,
            CategoryAppOrder::Alphabetical => CategoryAppOrder::ByUsage,
        }
    }
}

impl SingletonFlagState for CategoryAppOrder {
    const STORED_FLAG: SingletonFlag = SingletonFlag::CategoryAppsSortedByUsage;
    const STORED_AS_SET: Self = CategoryAppOrder::ByUsage;
    const STORED_AS_CLEARED: Self = CategoryAppOrder::Alphabetical;
}

impl From<CategoryAppOrder> for SwitchPosition {
    fn from(category_app_order: CategoryAppOrder) -> Self {
        match category_app_order {
            CategoryAppOrder::ByUsage => SwitchPosition::On,
            CategoryAppOrder::Alphabetical => SwitchPosition::Off,
        }
    }
}

#[derive(Clone, Copy)]
pub struct LauncherOptions {
    pub open_app_listing: OpenAppListing,
    pub category_app_order: CategoryAppOrder,
}

impl Default for LauncherOptions {
    fn default() -> Self {
        Self {
            open_app_listing: OpenAppListing::Listed,
            category_app_order: CategoryAppOrder::Alphabetical,
        }
    }
}

impl LauncherOptions {
    pub fn load() -> Task<LauncherSettingsMessage> {
        Task::batch([
            Task::perform(
                sqlite_singleton_flag::load(OpenAppListing::Listed),
                LauncherSettingsMessage::HideOpenAppsLoaded,
            ),
            Task::perform(
                sqlite_singleton_flag::load(CategoryAppOrder::Alphabetical),
                LauncherSettingsMessage::SortByUsageLoaded,
            ),
        ])
    }

    fn toggle(&mut self, key: LauncherIndicatorKey) -> NodeAction<LauncherSettingsMessage> {
        let label = "singleton flag: save".to_owned();
        NodeAction::Run(match key {
            LauncherIndicatorKey::HideOpenApps => {
                self.open_app_listing = self.open_app_listing.toggled();
                logged_failure_task(label, sqlite_singleton_flag::save(self.open_app_listing))
            }
            LauncherIndicatorKey::SortByUsage => {
                self.category_app_order = self.category_app_order.toggled();
                logged_failure_task(label, sqlite_singleton_flag::save(self.category_app_order))
            }
        })
    }

    pub fn update(
        &mut self,
        message: &LauncherSettingsMessage,
    ) -> NodeAction<LauncherSettingsMessage> {
        match message {
            LauncherSettingsMessage::HideOpenAppsLoaded(open_app_listing) => {
                self.open_app_listing = *open_app_listing;
                NodeAction::None
            }
            LauncherSettingsMessage::SortByUsageLoaded(category_app_order) => {
                self.category_app_order = *category_app_order;
                NodeAction::None
            }
            LauncherSettingsMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::Node(SettingMessage::Pressed),
            }) => self.toggle(*key),
            LauncherSettingsMessage::Indicator(_) | LauncherSettingsMessage::State(_) => {
                NodeAction::None
            }
        }
    }
}
