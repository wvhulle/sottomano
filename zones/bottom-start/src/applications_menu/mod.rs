pub mod app_ranking;
pub mod category_group;
mod launch_usage;
pub mod menu_routing;
mod sqlite_app_launches;

use std::borrow::Cow;

use sottomano_surfaces::{
    hover_cards::hover_source_value::HoverSourceValue,
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupInstance, IndicatorGroupKey},
};
use sottomano_system_readings::desktop_windows_apps::{
    app_launch_history::LaunchTracker,
    desktop_entry_app_catalog::{AppCategory, LaunchableApp},
    installed_app_package::InstalledAppPackageSource,
    nix_package_facts::NixPackageFactsSource,
};

use self::{
    app_ranking::{AppLaunchUsage, FrequentAppScope, frequent_apps_shown},
    category_group::{CategoryFromParent, CategoryGroup},
};
use crate::settings_menu::launcher_settings_group::launcher_options::{
    CategoryAppOrder, OpenAppListing,
};

const FREQUENT_GROUP_NAME: &str = "frequent";

#[derive(Clone, Copy)]
pub struct ApplicationsFromParent<'parent> {
    pub open_app_listing: OpenAppListing,
    pub category_app_order: CategoryAppOrder,
    pub icon_catalog: &'parent IconCatalog,
}

pub struct ApplicationsMenu {
    pub category_groups: Vec<CategoryGroup>,
    launch_tracker: LaunchTracker,
    pub usage: AppLaunchUsage,
    pub installed_package: HoverSourceValue<InstalledAppPackageSource>,
    pub package_facts: HoverSourceValue<NixPackageFactsSource>,
}

impl Default for ApplicationsMenu {
    fn default() -> Self {
        Self {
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
            .map(CategoryGroup::from)
            .collect(),
            launch_tracker: LaunchTracker::default(),
            usage: AppLaunchUsage::default(),
            installed_package: HoverSourceValue::default(),
            package_facts: HoverSourceValue::default(),
        }
    }
}

impl ApplicationsMenu {
    #[must_use]
    pub fn frequent_group_key() -> IndicatorGroupKey {
        IndicatorGroupKey {
            family: IndicatorGroupFamily::AppLaunchers,
            instance: IndicatorGroupInstance::Durable(Cow::Borrowed(FREQUENT_GROUP_NAME)),
        }
    }

    pub fn adopt_catalog(&mut self, catalog: &[LaunchableApp]) {
        self.category_groups.iter_mut().for_each(|group| {
            group.apps = catalog
                .iter()
                .filter(|app| app.category == group.category)
                .cloned()
                .collect();
        });
    }

    #[must_use]
    pub fn app_ids(&self) -> Vec<String> {
        self.category_groups
            .iter()
            .flat_map(|group| group.apps.iter().map(|app| app.app_id.clone()))
            .collect()
    }

    fn category_input<'menu>(
        &'menu self,
        input: ApplicationsFromParent<'menu>,
    ) -> CategoryFromParent<'menu> {
        CategoryFromParent {
            usage: &self.usage,
            category_app_order: input.category_app_order,
            icon_catalog: input.icon_catalog,
        }
    }

    fn frequent_scope(&self, output: &str) -> FrequentAppScope {
        self.usage
            .frequent_by_output
            .get(output)
            .map_or(FrequentAppScope::ThisWorkspace, |frequent| frequent.scope)
    }

    fn frequent_apps_on(
        &self,
        output: &str,
        open_app_listing: OpenAppListing,
        maximum_frequent_apps: usize,
    ) -> impl Iterator<Item = &LaunchableApp> {
        let frequent_apps = self
            .usage
            .frequent_by_output
            .get(output)
            .map_or(&[][..], |frequent| frequent.apps.as_slice());
        frequent_apps_shown(frequent_apps, open_app_listing, maximum_frequent_apps)
    }
}
