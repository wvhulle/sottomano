use corredo::popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout};
use iced::Task;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, GroupFilling, MenuFocus, MenuGroup, MenuNode, NodeAction, NodeStateMessage,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_source_value::HoverReadStage,
    menu_handles::{menu_pins::GroupMenuPin, node_key::NodeKey},
    node_paths::{
        IndicatorPath,
        group_paths::{BottomGroupPath, BottomStartGroupPath, GroupPath},
        indicator_paths::{BottomIndicatorPath, BottomStartIndicatorPath},
    },
    shell_theme::{
        engaged_looks::glyph_looks, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::desktop_windows_apps::{
    desktop_entry_app_catalog::{AppCategory, LaunchableApp},
    installed_app_package::{
        AppProgram, Error as InstalledPackageError, InstalledAppPackage, InstalledAppPackageSource,
    },
    nix_package_facts::{
        Error as NixFactsError, InspectedProgram, NixPackageFacts, NixPackageFactsSource,
    },
};
use sottomano_toml_config::Config;

use super::{
    ApplicationsFromParent, ApplicationsMenu,
    category_group::{CategoryGroupMessage, CategoryInput},
};
use crate::{BottomStartParentState, BottomStartZone};

#[derive(Debug, Clone)]
pub enum ApplicationsMenuMessage {
    Category(AppCategory, CategoryGroupMessage),
    CatalogRead(Vec<LaunchableApp>),
    Shared(NodeStateMessage),
    InstalledPackageRead(Box<Result<InstalledAppPackage, InstalledPackageError>>),
    PackageFactsRead(Box<Result<NixPackageFacts, NixFactsError>>),
}

fn focused_app_program(focus: &MenuFocus, launchable_apps: &[LaunchableApp]) -> Option<AppProgram> {
    let (MenuFocus::Row(IndicatorPath::Bottom(BottomIndicatorPath::Start(
        BottomStartIndicatorPath::Applications(placed),
    )))
    | MenuFocus::PanelCard(GroupMenuPin::Item(IndicatorPath::Bottom(
        BottomIndicatorPath::Start(BottomStartIndicatorPath::Applications(placed)),
    )))) = focus
    else {
        return None;
    };
    launchable_apps
        .iter()
        .find(|app| app.category == placed.group && app.app_id == placed.child)
        .map(|app| AppProgram {
            app_id: app.app_id.clone(),
            program: app.launch.program.clone(),
            arguments: app.launch.arguments.clone(),
        })
}

impl ApplicationsMenu {
    fn frequent_rows<'node>(
        &'node self,
        input: ApplicationsFromParent<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ApplicationsMenuMessage>> {
        let category_input = self.category_input(input);
        input
            .frequent_apps(config.app_launcher.maximum_frequent_apps)
            .flat_map(|app| {
                let category = app.category;
                let group = &self[category];
                let held_app = group
                    .indicators
                    .contains_key(&app.app_id)
                    .then(|| app.app_id.clone());
                group
                    .indicator_rows(
                        held_app,
                        category_input,
                        &app.category,
                        &group.state,
                        config,
                        clock,
                        layout,
                    )
                    .map(move |row| {
                        row.map(move |message| ApplicationsMenuMessage::Category(category, message))
                    })
            })
            .collect()
    }

    fn follow_focused_app(
        &mut self,
        focus: &MenuFocus,
        launchable_apps: &[LaunchableApp],
        config: &Config,
    ) -> NodeAction<ApplicationsMenuMessage> {
        let Some(app_program) = focused_app_program(focus, launchable_apps) else {
            self.installed_package.stop();
            self.package_facts.stop();
            return NodeAction::None;
        };
        if let HoverReadStage::Reading { source, .. } = &self.installed_package.hover_read
            && source.app_program == app_program
        {
            return NodeAction::None;
        }
        NodeAction::Run(Task::batch([
            self.installed_package.start_hover(
                InstalledAppPackageSource {
                    app_program: app_program.clone(),
                },
                |received| ApplicationsMenuMessage::InstalledPackageRead(Box::new(received)),
            ),
            self.package_facts.start_hover(
                NixPackageFactsSource {
                    program: InspectedProgram::Installed(app_program),
                    upstream_branch: config.window_list.nixpkgs_branch.clone(),
                    nixos_flake: config.window_list.nixos_flake.clone(),
                },
                |received| ApplicationsMenuMessage::PackageFactsRead(Box::new(received)),
            ),
        ]))
    }
}

impl MenuNode for ApplicationsMenu {
    type Zone = BottomStartZone;

    fn child_input<'node>(
        &'node self,
        parent_state: BottomStartParentState<'node>,
        _config: &'node Config,
    ) -> Self::ChildInput<'node> {
        self.category_input(parent_state.applications)
    }

    fn menu_cascades<'node>(
        &'node self,
        parent_state: BottomStartParentState<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, ApplicationsMenuMessage>> {
        let input = parent_state.applications;
        let category_groups = self.group_cascades(
            self.category_input(input),
            config,
            clock,
            layout,
            open_submenus,
        );
        let frequent_group = input
            .frequent_apps(config.app_launcher.maximum_frequent_apps)
            .next()
            .map(|_| {
                CascadeGroup::with_rows_when_open(
                    GroupPath::Bottom(BottomGroupPath::Start(
                        BottomStartGroupPath::FrequentApplications,
                    )),
                    GroupFilling::Filled,
                    MenuRow::new(
                        MenuRowContent::new(input.frequent_scope().submenu_title()).icon(
                            glyph_looks(
                                Phosphor::ClockCounterClockwise(Weight::Regular).into(),
                                StatusLook::default(),
                                config.theme.font.icon_size_px,
                            ),
                        ),
                    )
                    .view(layout, menu_metrics(config)),
                    open_submenus,
                    || self.frequent_rows(input, config, clock, layout),
                )
            });
        category_groups.into_iter().chain(frequent_group).collect()
    }

    fn update(
        &mut self,
        message: ApplicationsMenuMessage,
        parent_state: BottomStartParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ApplicationsMenuMessage> {
        let parent_state = parent_state.applications;

        match message {
            ApplicationsMenuMessage::Category(category, _) => {
                let input = CategoryInput {
                    installed_package: &self.installed_package,
                    package_facts: &self.package_facts,
                    app_launches: parent_state.app_launches,
                    category_app_order: parent_state.category_app_order,
                    icon_catalog: parent_state.icon_catalog,
                };
                match self.groups.get_mut(&category) {
                    Some(group) => {
                        MenuGroup::update(group, category, message, input, config, clock)
                    }
                    None => NodeAction::None,
                }
            }
            ApplicationsMenuMessage::CatalogRead(_) => {
                let input = CategoryInput {
                    installed_package: &self.installed_package,
                    package_facts: &self.package_facts,
                    app_launches: parent_state.app_launches,
                    category_app_order: parent_state.category_app_order,
                    icon_catalog: parent_state.icon_catalog,
                };
                self.groups
                    .iter_mut()
                    .map(|(category, group)| {
                        group.menu_reading_changed(*category, input, config, clock)
                    })
                    .collect()
            }
            ApplicationsMenuMessage::InstalledPackageRead(received) => {
                self.installed_package.receive(*received, clock);
                NodeAction::None
            }
            ApplicationsMenuMessage::PackageFactsRead(received) => {
                self.package_facts.receive(*received, clock);
                NodeAction::None
            }
            ApplicationsMenuMessage::Shared(shared) => {
                let followed_app = match &shared {
                    NodeStateMessage::Focus(focus) => self.follow_focused_app(
                        focus,
                        &parent_state.app_launches.launchable_apps,
                        config,
                    ),
                    _ => NodeAction::None,
                };
                let input = CategoryInput {
                    installed_package: &self.installed_package,
                    package_facts: &self.package_facts,
                    app_launches: parent_state.app_launches,
                    category_app_order: parent_state.category_app_order,
                    icon_catalog: parent_state.icon_catalog,
                };
                let group_actions = self.groups.iter_mut().map(|(category, group)| {
                    group.state_changed(*category, shared.clone(), input, config, clock)
                });
                [followed_app].into_iter().chain(group_actions).collect()
            }
        }
    }
}
