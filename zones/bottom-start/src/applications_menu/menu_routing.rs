use corredo::popovers::{MenuEntry, MenuItem, MenuRow, MenuRowContent, MenuRowLayout, MenuSubmenu};
use iced::{
    Element,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    indicator_group_identity::IndicatorGroupIdentity,
    menu_handles::node_key::NodeKey,
    shell_theme::{
        engaged_looks::glyph_looks, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::desktop_windows_apps::desktop_entry_app_catalog::AppCategory;
use sottomano_toml_config::Config;

use super::{
    ApplicationsFromParent, ApplicationsMenu,
    category_group::{CategoryGroup, CategoryGroupMessage},
};

#[derive(Debug, Clone)]
pub enum ApplicationsMenuMessage {
    Category(AppCategory, CategoryGroupMessage),
    Shared(NodeStateMessage),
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

    fn group_headers<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        input: ApplicationsFromParent<'node>,
        output: &str,
    ) -> Vec<CascadeGroup<'node, ApplicationsMenuMessage>> {
        let category_headers = self.listed_category_groups().map(|group| {
            let category = group.category;
            CascadeGroup {
                identity: group.state.identity.clone(),
                header: group
                    .view(
                        config,
                        clock,
                        DrawPlacement::MenuHeader(layout),
                        self.category_input(input),
                        (),
                    )
                    .map(move |message| ApplicationsMenuMessage::Category(category, message)),
                rows: Vec::new(),
            }
        });
        let frequent_header = self
            .frequent_apps_on(
                output,
                input.open_app_listing,
                config.app_launcher.maximum_frequent_apps,
            )
            .next()
            .map(|_| CascadeGroup {
                identity: ApplicationsMenu::frequent_identity(),
                header: MenuRow::new(
                    MenuRowContent::new(self.frequent_scope(output).submenu_title()).icon(
                        glyph_looks(
                            Phosphor::ClockCounterClockwise(Weight::Regular).into(),
                            StatusLook::default(),
                            config.theme.font.icon_size_px,
                        ),
                    ),
                )
                .view(layout, menu_metrics(config)),
                rows: Vec::new(),
            });
        category_headers.chain(frequent_header).collect()
    }

    #[must_use]
    pub fn submenus<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        input: ApplicationsFromParent<'node>,
        output: &str,
    ) -> Vec<MenuEntry<'node, NodeKey, ApplicationsMenuMessage>> {
        self.group_headers(config, clock, layout, input, output)
            .into_iter()
            .map(|group| MenuSubmenu::new(NodeKey::Group(group.identity), group.header).into())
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
    ) -> Vec<CascadeGroup<'node, ApplicationsMenuMessage>> {
        self.group_headers(config, clock, layout, input, output)
            .into_iter()
            .map(|group| CascadeGroup {
                rows: self.submenu_rows(&group.identity, config, layout, input, output),
                ..group
            })
            .collect()
    }

    #[must_use]
    pub fn submenu_rows<'node>(
        &self,
        open_group: &IndicatorGroupIdentity,
        config: &Config,
        layout: MenuRowLayout,
        input: ApplicationsFromParent<'_>,
        output: &str,
    ) -> Vec<MenuItem<'node, ApplicationsMenuMessage>> {
        let category_input = self.category_input(input);
        if *open_group == ApplicationsMenu::frequent_identity() {
            return self
                .frequent_apps_on(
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
                    let row =
                        group.named_app_menu_item(&app.app_id, config, layout, category_input)?;
                    Some(
                        row.map(move |message| {
                            ApplicationsMenuMessage::Category(category, message)
                        }),
                    )
                })
                .collect();
        }
        self.category_groups
            .iter()
            .filter(|group| group.state.identity == *open_group)
            .flat_map(|group| {
                let category = group.category;
                group
                    .rows_view(config, layout, category_input)
                    .into_iter()
                    .map(move |row| {
                        row.map(move |message| ApplicationsMenuMessage::Category(category, message))
                    })
            })
            .collect()
    }

    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> Option<HoverCard> {
        self.category_groups
            .iter()
            .find(|group| group.state.identity == key.group)?
            .card(&key.name, config, clock, &self.usage)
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
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => {
                Column::with_children(self.group_views(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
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
            ApplicationsMenuMessage::Shared(shared) => NodeAction::Batch(
                self.category_groups
                    .iter_mut()
                    .map(|group| {
                        let category = group.category;
                        group
                            .update(
                                CategoryGroupMessage::State(shared.clone()),
                                config,
                                clock,
                                (),
                            )
                            .map(move |message| {
                                ApplicationsMenuMessage::Category(category, message)
                            })
                    })
                    .collect(),
            ),
        }
    }
}
