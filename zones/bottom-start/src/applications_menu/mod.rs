use sottomano_surfaces::menu_handles::{
    menu_labels::MenuLabel, zone_menu_keys::BottomStartMenuKey,
};
pub mod app_ranking;
pub mod category_group;
pub mod launch_usage;
pub mod menu_routing;
mod sqlite_app_launches;

use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_panel_nodes::group_indicators::node_tree::panel_node::PanelNode;
use sottomano_surfaces::{
    hover_cards::hover_source_value::HoverSourceValue,
    icon_catalog::drawable_icon_catalog::IconCatalog,
};
use sottomano_system_readings::desktop_windows_apps::{
    desktop_entry_app_catalog::{AppCategory, LaunchableApp},
    installed_app_package::InstalledAppPackageSource,
    nix_package_facts::NixPackageFactsSource,
};

use self::{
    app_ranking::{FrequentAppScope, frequent_apps_shown},
    category_group::{CategoryGroup, CategoryInput},
    launch_usage::AppLaunches,
    menu_routing::ApplicationsMenuMessage,
};
use crate::settings_menu::launcher_settings_group::launcher_options::{
    CategoryAppOrder, OpenAppListing,
};

#[derive(Clone, Copy)]
pub struct ApplicationsFromParent<'parent> {
    pub app_launches: &'parent AppLaunches,
    pub open_app_listing: OpenAppListing,
    pub category_app_order: CategoryAppOrder,
    pub icon_catalog: &'parent IconCatalog,
    pub output: &'parent str,
}

pub struct ApplicationsMenu {
    pub groups: BTreeMap<AppCategory, CategoryGroup>,
    pub installed_package: HoverSourceValue<InstalledAppPackageSource>,
    pub package_facts: HoverSourceValue<NixPackageFactsSource>,
}

impl Default for ApplicationsMenu {
    fn default() -> Self {
        Self {
            groups: [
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
            .map(|category| (category, CategoryGroup::from(category)))
            .collect(),
            installed_package: HoverSourceValue::default(),
            package_facts: HoverSourceValue::default(),
        }
    }
}

impl ApplicationsMenu {
    fn category_input<'menu>(
        &'menu self,
        input: ApplicationsFromParent<'menu>,
    ) -> CategoryInput<'menu> {
        CategoryInput {
            installed_package: &self.installed_package,
            package_facts: &self.package_facts,
            app_launches: input.app_launches,
            category_app_order: input.category_app_order,
            icon_catalog: input.icon_catalog,
        }
    }
}

impl<'parent> ApplicationsFromParent<'parent> {
    fn frequent_scope(self) -> FrequentAppScope {
        self.app_launches
            .usage
            .frequent_by_output
            .get(self.output)
            .map_or(FrequentAppScope::ThisWorkspace, |frequent| frequent.scope)
    }

    fn frequent_apps(
        self,
        maximum_frequent_apps: usize,
    ) -> impl Iterator<Item = &'parent LaunchableApp> {
        let frequent_apps = self
            .app_launches
            .usage
            .frequent_by_output
            .get(self.output)
            .map_or(&[][..], |frequent| frequent.apps.as_slice());
        frequent_apps_shown(frequent_apps, self.open_app_listing, maximum_frequent_apps)
    }
}

impl Index<AppCategory> for ApplicationsMenu {
    type Output = CategoryGroup;

    fn index(&self, category: AppCategory) -> &Self::Output {
        &self.groups[&category]
    }
}

impl Display for ApplicationsMenu {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(MenuLabel::from(BottomStartMenuKey::Applications).title)
    }
}

impl PanelNode for ApplicationsMenu {
    type ChildKey = AppCategory;
    type Child = CategoryGroup;
    type ChildMessage = ApplicationsMenuMessage;
    type ChildInput<'parent> = CategoryInput<'parent>;
    type Message = ApplicationsMenuMessage;

    fn child_keys(&self) -> impl Iterator<Item = AppCategory> {
        self.groups.keys().copied()
    }
}
