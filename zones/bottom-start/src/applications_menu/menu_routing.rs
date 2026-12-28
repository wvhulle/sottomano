use corredo::popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout};
use iced::{
    Element, Task,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, CascadeGroup, DrawPlacement, MenuFocus, MenuGroup, NodeAction, NodeStateMessage,
    PanelNode, panel_node::PanelNode as IndexedNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        IndicatorKey, hover_card_body::shown_hover_card::HoverCard,
        hover_source_value::HoverReadStage,
    },
    menu_handles::{menu_pins::GroupMenuPin, node_key::NodeKey},
    shell_theme::{
        engaged_looks::glyph_looks, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::desktop_windows_apps::{
    desktop_entry_app_catalog::AppCategory,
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

#[derive(Debug, Clone)]
pub enum ApplicationsMenuMessage {
    Category(AppCategory, CategoryGroupMessage),
    Shared(NodeStateMessage),
    InstalledPackageRead(Box<Result<InstalledAppPackage, InstalledPackageError>>),
    PackageFactsRead(Box<Result<NixPackageFacts, NixFactsError>>),
}

impl ApplicationsMenu {
    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        input: ApplicationsFromParent<'node>,
        output: &str,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, ApplicationsMenuMessage>> {
        let category_groups = self.group_cascades(
            self.category_input(input),
            config,
            clock,
            layout,
            open_submenus,
        );
        let frequent_group = self
            .frequent_apps_on(
                output,
                input.open_app_listing,
                config.app_launcher.maximum_frequent_apps,
            )
            .next()
            .map(|_| {
                CascadeGroup::with_rows_when_open(
                    ApplicationsMenu::frequent_group_key(),
                    MenuRow::new(
                        MenuRowContent::new(self.frequent_scope(output).submenu_title()).icon(
                            glyph_looks(
                                Phosphor::ClockCounterClockwise(Weight::Regular).into(),
                                StatusLook::default(),
                                config.theme.font.icon_size_px,
                            ),
                        ),
                    )
                    .view(layout, menu_metrics(config)),
                    open_submenus,
                    || self.frequent_rows(input, output, config, clock, layout),
                )
            });
        category_groups.into_iter().chain(frequent_group).collect()
    }

    fn frequent_rows<'node>(
        &'node self,
        input: ApplicationsFromParent<'node>,
        output: &str,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ApplicationsMenuMessage>> {
        let category_input = self.category_input(input);
        self.frequent_apps_on(
            output,
            input.open_app_listing,
            config.app_launcher.maximum_frequent_apps,
        )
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

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        input: ApplicationsFromParent<'_>,
        config: &Config,
        clock: Clock,
    ) -> Option<HoverCard> {
        match self.group_card(key, self.category_input(input), config, clock) {
            CardOffer::Card(app_card) => Some(app_card),
            CardOffer::NoCard => None,
        }
    }

    fn focused_app_program(&self, focus: &MenuFocus) -> Option<AppProgram> {
        let (MenuFocus::Row(key) | MenuFocus::PanelCard(GroupMenuPin::Item(key))) = focus else {
            return None;
        };
        let app = self
            .groups
            .values()
            .find(|group| group.state.key == key.group)?
            .apps
            .iter()
            .find(|app| app.app_id == *key.name)?;
        Some(AppProgram {
            app_id: app.app_id.clone(),
            program: app.launch.program.clone(),
            arguments: app.launch.arguments.clone(),
        })
    }

    fn follow_focused_app(
        &mut self,
        focus: &MenuFocus,
        config: &Config,
    ) -> NodeAction<ApplicationsMenuMessage> {
        let Some(app_program) = self.focused_app_program(focus) else {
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

impl PanelNode for ApplicationsMenu {
    type Message = ApplicationsMenuMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ApplicationsFromParent<'parent>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        (): (),
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ApplicationsMenuMessage> {
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => {
                Column::with_children(self.group_views(
                    self.category_input(parent_state),
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                ))
                .into()
            }
            DrawPlacement::PanelItem => Row::with_children(self.group_views(
                self.category_input(parent_state),
                config,
                clock,
                DrawPlacement::PanelItem,
            ))
            .into(),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: ApplicationsMenuMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ApplicationsMenuMessage> {
        match message {
            ApplicationsMenuMessage::Category(category, _) => {
                let input = CategoryInput {
                    installed_package: &self.installed_package,
                    package_facts: &self.package_facts,
                    usage: &self.usage,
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
                    NodeStateMessage::Focus(focus) => self.follow_focused_app(focus, config),
                    _ => NodeAction::None,
                };
                let input = CategoryInput {
                    installed_package: &self.installed_package,
                    package_facts: &self.package_facts,
                    usage: &self.usage,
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
