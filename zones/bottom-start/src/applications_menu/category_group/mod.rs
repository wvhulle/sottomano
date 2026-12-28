use sottomano_panel_nodes::group_indicators::node_tree::ListedIndicator;
pub mod app_launcher_indicator;

use std::{
    borrow::Cow,
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_compositor_model::compositor_requests::CompositorRequest;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, KeyedGroupMessage, NodeAction, NodeGestures,
        NodeStateMessage, Presence, panel_node::PanelNode,
    },
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::{clock::Clock, terminal_command::TerminalCommand},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_source_value::HoverSourceValue,
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupInstance, IndicatorGroupKey},
};
use sottomano_system_readings::desktop_windows_apps::{
    desktop_entry_app_catalog::{AppCategory, LaunchSurface, LaunchableApp},
    installed_app_package::InstalledAppPackageSource,
    nix_package_facts::NixPackageFactsSource,
};
use sottomano_toml_config::Config;

use self::app_launcher_indicator::{AppLauncher, LauncherAppMessage};
use super::{
    ApplicationsMenu,
    app_ranking::{AppLaunchUsage, apps_in_order},
    menu_routing::ApplicationsMenuMessage,
};
use crate::settings_menu::launcher_settings_group::launcher_options::CategoryAppOrder;

const fn category_glyph(category: AppCategory) -> Phosphor {
    match category {
        AppCategory::Development => Phosphor::Code(Weight::Regular),
        AppCategory::Education => Phosphor::GraduationCap(Weight::Regular),
        AppCategory::Game => Phosphor::GameController(Weight::Regular),
        AppCategory::Graphics => Phosphor::Palette(Weight::Regular),
        AppCategory::Multimedia => Phosphor::FilmStrip(Weight::Regular),
        AppCategory::Network => Phosphor::Globe(Weight::Regular),
        AppCategory::Office => Phosphor::Briefcase(Weight::Regular),
        AppCategory::Science => Phosphor::Atom(Weight::Regular),
        AppCategory::Settings => Phosphor::Gear(Weight::Regular),
        AppCategory::System => Phosphor::Cpu(Weight::Regular),
        AppCategory::Utility => Phosphor::Wrench(Weight::Regular),
        AppCategory::Other => Phosphor::DotsThree(Weight::Regular),
    }
}

fn launch_request(app: &LaunchableApp, config: &Config) -> CompositorRequest {
    let launch = app.launch.clone();
    match app.launch_surface {
        LaunchSurface::Terminal => TerminalCommand::running(config, launch).into(),
        LaunchSurface::Graphical => CompositorRequest::Spawn(launch),
    }
}

#[derive(Debug, Clone)]
pub enum CategoryGroupMessage {
    Indicator(KeyedChildEvent<String, LauncherAppMessage>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct CategoryInput<'parent> {
    pub usage: &'parent AppLaunchUsage,
    pub category_app_order: CategoryAppOrder,
    pub icon_catalog: &'parent IconCatalog,
    pub installed_package: &'parent HoverSourceValue<InstalledAppPackageSource>,
    pub package_facts: &'parent HoverSourceValue<NixPackageFactsSource>,
}

pub struct CategoryGroup {
    pub category: AppCategory,
    pub state: GroupState,
    pub apps: Vec<LaunchableApp>,
    pub indicators: BTreeMap<String, Box<dyn IndicatorNode<CategoryGroup>>>,
}

impl From<KeyedChildEvent<String, LauncherAppMessage>> for CategoryGroupMessage {
    fn from(event: KeyedChildEvent<String, LauncherAppMessage>) -> Self {
        CategoryGroupMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for CategoryGroupMessage {
    fn from(message: NodeStateMessage) -> Self {
        CategoryGroupMessage::State(message)
    }
}

impl Index<String> for CategoryGroup {
    type Output = dyn IndicatorNode<CategoryGroup>;

    fn index(&self, key: String) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for CategoryGroup {
    type ChildKey = String;
    type Child = dyn IndicatorNode<CategoryGroup>;
    type ChildMessage = LauncherAppMessage;
    type ChildInput<'parent> = CategoryInput<'parent>;
    type Message = CategoryGroupMessage;

    fn child_keys(&self) -> impl Iterator<Item = String> {
        self.indicators.keys().cloned()
    }
}

impl Display for CategoryGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.category.title())
    }
}

impl From<AppCategory> for CategoryGroup {
    fn from(category: AppCategory) -> Self {
        Self {
            category,
            state: GroupState::from(IndicatorGroupKey {
                family: IndicatorGroupFamily::AppLaunchers,
                instance: IndicatorGroupInstance::Durable(Cow::Borrowed(category.stored_name())),
            }),
            apps: Vec::new(),
            indicators: BTreeMap::new(),
        }
    }
}

impl CategoryGroup {
    pub fn adopt_apps(&mut self, apps: Vec<LaunchableApp>) {
        self.indicators
            .retain(|app_id, _entry| apps.iter().any(|app| app.app_id == *app_id));
        apps.iter().for_each(|app| {
            Self::renew_indicator(
                &mut self.indicators,
                (app.app_id.clone(), Box::new(AppLauncher::from(app.clone()))),
                &self.state,
            );
        });
        self.apps = apps;
    }
}

fn dismissed_menu_for(request: CompositorRequest) -> NodeAction<CategoryGroupMessage> {
    [ShellRequest::DismissMenu, ShellRequest::Compositor(request)]
        .into_iter()
        .map(NodeAction::Shell)
        .collect()
}

impl GroupNode for CategoryGroup {
    type Parent = ApplicationsMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered("Each app", AppLauncher::listed_sections())
                .pressed(&AppLauncher::listed_presses()),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn presence(&self, _input: CategoryInput<'_>) -> Presence {
        if self.apps.is_empty() {
            Presence::Unlisted
        } else {
            Presence::Listed
        }
    }

    fn child_input<'node>(&'node self, input: CategoryInput<'node>) -> CategoryInput<'node> {
        input
    }

    fn row_keys(&self, input: CategoryInput<'_>) -> Vec<String> {
        apps_in_order(
            &self.apps,
            input.category_app_order,
            &input.usage.most_used_app_ids,
        )
        .into_iter()
        .map(|app| app.app_id.clone())
        .collect()
    }

    fn headline<'node>(
        &'node self,
        _input: CategoryInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: IconGlyph::from(category_glyph(self.category))
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        message: CategoryGroupMessage,
        _input: CategoryInput<'_>,
        config: &Config,
        _clock: Clock,
    ) -> NodeAction<CategoryGroupMessage> {
        match message {
            CategoryGroupMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(LauncherAppMessage::Launch) => {
                    match self.apps.iter().find(|app| app.app_id == key) {
                        Some(app) => dismissed_menu_for(launch_request(app, config)),
                        None => NodeAction::None,
                    }
                }
                ChildEvent::Node(LauncherAppMessage::JumpToWindow(window)) => {
                    dismissed_menu_for(CompositorRequest::FocusWindow(window))
                }
                ChildEvent::State(message) => {
                    Self::indicator_state_changed(&mut self.indicators, key, message, &self.state)
                }
            },
            CategoryGroupMessage::State(message) => {
                Self::group_state_changed(&mut self.indicators, message, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: CategoryInput<'_>,
        _config: &Config,
    ) -> Subscription<CategoryGroupMessage> {
        Subscription::none()
    }
}

impl From<KeyedGroupMessage<AppCategory, CategoryGroupMessage>> for ApplicationsMenuMessage {
    fn from(keyed: KeyedGroupMessage<AppCategory, CategoryGroupMessage>) -> Self {
        ApplicationsMenuMessage::Category(keyed.key, keyed.message)
    }
}

impl TryFrom<ApplicationsMenuMessage> for CategoryGroupMessage {
    type Error = ApplicationsMenuMessage;

    fn try_from(message: ApplicationsMenuMessage) -> Result<Self, ApplicationsMenuMessage> {
        match message {
            ApplicationsMenuMessage::Category(_category, message) => Ok(message),
            other => Err(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use sottomano_panel_nodes::group_indicators::node_tree::panel_node::PanelNode;
    use sottomano_system_readings::desktop_windows_apps::desktop_entry_app_catalog::AppCategory;

    use super::CategoryGroup;

    #[test]
    fn an_app_that_disappeared_has_no_child() {
        let category = CategoryGroup::from(AppCategory::Office);
        assert!(
            category
                .present_child(&"uninstalled-app".to_owned())
                .is_none()
        );
    }
}
