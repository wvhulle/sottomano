pub mod app_launcher_indicator;

use std::{
    borrow::Cow,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_compositor_model::compositor_requests::CompositorRequest;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage,
        panel_node::PanelNode,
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
use super::app_ranking::{AppLaunchUsage, apps_in_order};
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
    pub indicators: ChildNodes<CategoryGroup>,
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
        &self.indicators[key]
    }
}

impl PanelNode for CategoryGroup {
    type ChildKey = String;
    type Child = dyn IndicatorNode<CategoryGroup>;
    type ChildMessage = LauncherAppMessage;
    type ChildInput<'parent> = CategoryInput<'parent>;
    type Message = CategoryGroupMessage;

    fn child_keys(&self) -> impl Iterator<Item = String> {
        self.indicators.entries.keys().cloned()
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
            indicators: ChildNodes::default(),
        }
    }
}

impl CategoryGroup {
    pub fn adopt_apps(&mut self, apps: Vec<LaunchableApp>) {
        self.indicators
            .entries
            .retain(|app_id, _entry| apps.iter().any(|app| app.app_id == *app_id));
        apps.iter().for_each(|app| {
            self.indicators.renew_quiet(
                &self.state,
                app.app_id.clone(),
                AppLauncher::from(app.clone()),
            );
        });
        self.apps = apps;
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        input: CategoryInput<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, CategoryGroupMessage>> {
        let ordered_apps = apps_in_order(
            &self.apps,
            input.category_app_order,
            &input.usage.most_used_app_ids,
        )
        .into_iter()
        .map(|app| app.app_id.clone());
        self.indicators
            .chosen_menu_rows(ordered_apps, input, &self.state, config, clock, layout)
            .collect()
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        input: CategoryInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, CategoryGroupMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(category_glyph(self.category))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    pub fn update(
        &mut self,
        message: CategoryGroupMessage,
        config: &Config,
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
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            CategoryGroupMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}

fn dismissed_menu_for(request: CompositorRequest) -> NodeAction<CategoryGroupMessage> {
    [ShellRequest::DismissMenu, ShellRequest::Compositor(request)]
        .into_iter()
        .map(NodeAction::Shell)
        .collect()
}
