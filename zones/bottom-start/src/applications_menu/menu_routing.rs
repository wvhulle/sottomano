use corredo::popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout};
use iced::{
    Element, Task,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, MenuFocus, NodeAction, NodeStateMessage, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        IndicatorKey,
        hover_card_body::shown_hover_card::HoverCard,
        hover_source_value::HoverReadStage,
        installed_package_sections::{installed_nix_facts_section, installed_package_section},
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
    category_group::{CategoryGroup, CategoryGroupMessage},
};

#[derive(Debug, Clone)]
pub enum ApplicationsMenuMessage {
    Category(AppCategory, CategoryGroupMessage),
    Shared(NodeStateMessage),
    InstalledPackageRead(Box<Result<InstalledAppPackage, InstalledPackageError>>),
    PackageFactsRead(Box<Result<NixPackageFacts, NixFactsError>>),
}

impl ApplicationsMenu {
    fn listed_category_groups(&self) -> impl Iterator<Item = &CategoryGroup> {
        self.category_groups
            .iter()
            .filter(|group| !group.apps.is_empty())
    }

    fn group_views<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        input: ApplicationsFromParent<'node>,
    ) -> Vec<Element<'node, ApplicationsMenuMessage>> {
        self.listed_category_groups()
            .map(|group| {
                let category = group.category;
                group
                    .view(config, clock, placement, self.category_input(input), ())
                    .map(move |message| ApplicationsMenuMessage::Category(category, message))
            })
            .collect()
    }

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
        let category_input = self.category_input(input);
        let category_groups = self.listed_category_groups().map(|group| {
            let category = group.category;
            CascadeGroup::with_rows_when_open(
                group.state.key.clone(),
                group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    category_input,
                    (),
                ),
                open_submenus,
                || group.rows_view(config, layout, category_input),
            )
            .map(move |message| ApplicationsMenuMessage::Category(category, message))
        });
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
                    || self.frequent_rows(config, layout, input, output),
                )
            });
        category_groups.chain(frequent_group).collect()
    }

    fn frequent_rows<'node>(
        &self,
        config: &Config,
        layout: MenuRowLayout,
        input: ApplicationsFromParent<'_>,
        output: &str,
    ) -> Vec<MenuItem<'node, ApplicationsMenuMessage>> {
        let category_input = self.category_input(input);
        self.frequent_apps_on(
            output,
            input.open_app_listing,
            config.app_launcher.maximum_frequent_apps,
        )
        .filter_map(|app| {
            let category = app.category;
            let group = self
                .category_groups
                .iter()
                .find(|group| group.category == category)?;
            let row = group.named_app_menu_item(&app.app_id, config, layout, category_input)?;
            Some(row.map(move |message| ApplicationsMenuMessage::Category(category, message)))
        })
        .collect()
    }

    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> Option<HoverCard> {
        let package_sections = match &self.installed_package.hover_read {
            HoverReadStage::Reading { source, .. } if source.app_program.app_id == *key.name => {
                vec![
                    self.installed_package.section(installed_package_section),
                    self.package_facts.section(installed_nix_facts_section),
                ]
            }
            HoverReadStage::Reading { .. } | HoverReadStage::Idle => Vec::new(),
        };
        self.category_groups
            .iter()
            .find(|group| group.state.key == key.group)?
            .card(&key.name, config, clock, &self.usage, package_sections)
    }

    fn focused_app_program(&self, focus: &MenuFocus) -> Option<AppProgram> {
        let (MenuFocus::Row(key) | MenuFocus::PanelCard(GroupMenuPin::Item(key))) = focus else {
            return None;
        };
        let app = self
            .category_groups
            .iter()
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
    type FromParent<'parent> = ApplicationsFromParent<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ApplicationsMenuMessage> {
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => {
                Column::with_children(self.group_views(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    from_parent,
                ))
                .into()
            }
            DrawPlacement::PanelItem => Row::with_children(self.group_views(
                config,
                clock,
                DrawPlacement::PanelItem,
                from_parent,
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
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ApplicationsMenuMessage> {
        match message {
            ApplicationsMenuMessage::Category(category, message) => NodeAction::Batch(
                self.category_groups
                    .iter_mut()
                    .filter(|group| group.category == category)
                    .map(|group| {
                        group
                            .update(message.clone(), config, clock, ())
                            .map(move |message| {
                                ApplicationsMenuMessage::Category(category, message)
                            })
                    })
                    .collect(),
            ),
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
                let group_actions = self.category_groups.iter_mut().map(|group| {
                    let category = group.category;
                    group
                        .update(
                            CategoryGroupMessage::State(shared.clone()),
                            config,
                            clock,
                            (),
                        )
                        .map(move |message| ApplicationsMenuMessage::Category(category, message))
                });
                NodeAction::Batch([followed_app].into_iter().chain(group_actions).collect())
            }
        }
    }
}
