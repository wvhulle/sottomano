use std::iter;

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription, Task,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode,
};
use sottomano_surfaces::{background_runtime::clock::Clock, menu_handles::node_key::NodeKey};
use sottomano_toml_config::Config;

use super::{
    SettingsMenu, SettingsMenuFromParent,
    launcher_settings_group::{LauncherSettingsGroup, LauncherSettingsMessage},
    notification_popups_group::{NotificationPopupsFromParent, NotificationPopupsMessage},
    notification_sounds_group::NotificationSoundsMessage,
    panels_group::{PanelsGroup, PanelsMessage},
    screen_edge_group::{ScreenEdgeGroup, ScreenEdgeMessage},
    sidebar_settings_group::SidebarSettingsMessage,
    theme_group::{ThemeGroup, ThemeGroupMessage},
    tooltips_group::TooltipsMessage,
    window_list_settings_group::WindowListSettingsMessage,
    windows_group::WindowsMessage,
};

#[derive(Debug, Clone)]
pub enum SettingsMenuMessage {
    Theme(ThemeGroupMessage),
    Panels(PanelsMessage),
    WindowListSettings(WindowListSettingsMessage),
    SidebarSettings(SidebarSettingsMessage),
    NotificationPopups(NotificationPopupsMessage),
    UrgencySounds(NotificationSoundsMessage),
    CategorySounds(NotificationSoundsMessage),
    Tooltips(TooltipsMessage),
    Windows(WindowsMessage),
    ScreenEdge(ScreenEdgeMessage),
    LauncherSettings(LauncherSettingsMessage),
    Shared(NodeStateMessage),
}

impl PanelNode for SettingsMenu {
    type Message = SettingsMenuMessage;
    type FromParent<'parent> = SettingsMenuFromParent<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, SettingsMenuMessage> {
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => {
                Column::with_children(self.group_views(
                    config,
                    clock,
                    from_parent,
                    DrawPlacement::GroupRow(layout),
                ))
                .into()
            }
            DrawPlacement::PanelItem => Row::with_children(self.group_views(
                config,
                clock,
                from_parent,
                DrawPlacement::PanelItem,
            ))
            .into(),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: SettingsMenuMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<SettingsMenuMessage> {
        match message {
            SettingsMenuMessage::Theme(message) => self
                .theme_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::Theme),
            SettingsMenuMessage::Panels(message) => self
                .panels_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::Panels),
            SettingsMenuMessage::WindowListSettings(message) => self
                .window_list_settings_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::WindowListSettings),
            SettingsMenuMessage::SidebarSettings(message) => self
                .sidebar_settings_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::SidebarSettings),
            SettingsMenuMessage::NotificationPopups(message) => self
                .notification_popups_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::NotificationPopups),
            SettingsMenuMessage::UrgencySounds(message) => self
                .urgency_sounds_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::UrgencySounds),
            SettingsMenuMessage::CategorySounds(message) => self
                .category_sounds_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::CategorySounds),
            SettingsMenuMessage::Tooltips(message) => self
                .tooltips_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::Tooltips),
            SettingsMenuMessage::Windows(message) => self
                .windows_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::Windows),
            SettingsMenuMessage::ScreenEdge(message) => self
                .screen_edge_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::ScreenEdge),
            SettingsMenuMessage::LauncherSettings(message) => self
                .launcher_settings_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::LauncherSettings),
            SettingsMenuMessage::Shared(shared) => {
                let restore = || shared.clone();
                NodeAction::Batch(
                    [
                        SettingsMenuMessage::Theme(ThemeGroupMessage::State(restore())),
                        SettingsMenuMessage::Panels(PanelsMessage::State(restore())),
                        SettingsMenuMessage::WindowListSettings(WindowListSettingsMessage::State(
                            restore(),
                        )),
                        SettingsMenuMessage::SidebarSettings(SidebarSettingsMessage::State(
                            restore(),
                        )),
                        SettingsMenuMessage::NotificationPopups(NotificationPopupsMessage::State(
                            restore(),
                        )),
                        SettingsMenuMessage::UrgencySounds(NotificationSoundsMessage::State(
                            restore(),
                        )),
                        SettingsMenuMessage::CategorySounds(NotificationSoundsMessage::State(
                            restore(),
                        )),
                        SettingsMenuMessage::Tooltips(TooltipsMessage::State(restore())),
                        SettingsMenuMessage::Windows(WindowsMessage::State(restore())),
                        SettingsMenuMessage::ScreenEdge(ScreenEdgeMessage::State(restore())),
                        SettingsMenuMessage::LauncherSettings(LauncherSettingsMessage::State(
                            restore(),
                        )),
                    ]
                    .into_iter()
                    .map(|restoring| self.update(restoring, config, clock, ()))
                    .collect(),
                )
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<SettingsMenuMessage> {
        Subscription::batch([
            self.theme_group
                .subscription(config, ())
                .map(SettingsMenuMessage::Theme),
            self.panels_group
                .subscription(config, ())
                .map(SettingsMenuMessage::Panels),
            self.window_list_settings_group
                .subscription(config, ())
                .map(SettingsMenuMessage::WindowListSettings),
            self.sidebar_settings_group
                .subscription(config, ())
                .map(SettingsMenuMessage::SidebarSettings),
            self.notification_popups_group
                .subscription(config, ())
                .map(SettingsMenuMessage::NotificationPopups),
            self.urgency_sounds_group
                .subscription(config, ())
                .map(SettingsMenuMessage::UrgencySounds),
            self.category_sounds_group
                .subscription(config, ())
                .map(SettingsMenuMessage::CategorySounds),
            self.tooltips_group
                .subscription(config, ())
                .map(SettingsMenuMessage::Tooltips),
            self.windows_group
                .subscription(config, ())
                .map(SettingsMenuMessage::Windows),
            self.screen_edge_group
                .subscription(config, ())
                .map(SettingsMenuMessage::ScreenEdge),
            self.launcher_settings_group
                .subscription(config, ())
                .map(SettingsMenuMessage::LauncherSettings),
        ])
    }
}

impl SettingsMenu {
    pub fn load(&self) -> Task<SettingsMenuMessage> {
        Task::batch([
            ThemeGroup::load().map(SettingsMenuMessage::Theme),
            ScreenEdgeGroup::load().map(SettingsMenuMessage::ScreenEdge),
            PanelsGroup::load().map(SettingsMenuMessage::Panels),
            self.windows_group.load().map(SettingsMenuMessage::Windows),
            LauncherSettingsGroup::load().map(SettingsMenuMessage::LauncherSettings),
        ])
    }
}

impl SettingsMenu {
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        input: SettingsMenuFromParent<'node>,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, SettingsMenuMessage>> {
        iter::once(
            CascadeGroup::with_rows_when_open(
                self.theme_group.state.key.clone(),
                self.theme_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    self.theme_input(&input),
                    (),
                ),
                open_submenus,
                || {
                    self.theme_group
                        .rows_view(config, clock, layout, self.theme_input(&input))
                },
            )
            .map(SettingsMenuMessage::Theme),
        )
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.panels_group.state.key.clone(),
                self.panels_group
                    .view(config, clock, DrawPlacement::GroupRow(layout), (), ()),
                open_submenus,
                || self.panels_group.rows_view(config, clock, layout),
            )
            .map(SettingsMenuMessage::Panels),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.sidebar_settings_group.state.key.clone(),
                self.sidebar_settings_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    input.workspace_switcher,
                    (),
                ),
                open_submenus,
                || {
                    self.sidebar_settings_group.rows_view(
                        config,
                        clock,
                        layout,
                        input.workspace_switcher,
                    )
                },
            )
            .map(SettingsMenuMessage::SidebarSettings),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.tooltips_group.state.key.clone(),
                self.tooltips_group
                    .view(config, clock, DrawPlacement::GroupRow(layout), (), ()),
                open_submenus,
                || self.tooltips_group.rows_view(config, clock, layout),
            )
            .map(SettingsMenuMessage::Tooltips),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.notification_popups_group.state.key.clone(),
                self.notification_popups_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    NotificationPopupsFromParent {
                        toast_arrangement: input.toast_arrangement,
                    },
                    (),
                ),
                open_submenus,
                || {
                    self.notification_popups_group.rows_view(
                        config,
                        clock,
                        layout,
                        input.toast_arrangement,
                    )
                },
            )
            .map(SettingsMenuMessage::NotificationPopups),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.screen_edge_group.state.key.clone(),
                self.screen_edge_group
                    .view(config, clock, DrawPlacement::GroupRow(layout), (), ()),
                open_submenus,
                || self.screen_edge_group.rows_view(config, clock, layout),
            )
            .map(SettingsMenuMessage::ScreenEdge),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.windows_group.state.key.clone(),
                self.windows_group
                    .view(config, clock, DrawPlacement::GroupRow(layout), (), ()),
                open_submenus,
                || self.windows_group.rows_view(config, clock, layout),
            )
            .map(SettingsMenuMessage::Windows),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.window_list_settings_group.state.key.clone(),
                self.window_list_settings_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    input.window_list,
                    (),
                ),
                open_submenus,
                || {
                    self.window_list_settings_group.rows_view(
                        config,
                        clock,
                        layout,
                        input.window_list,
                    )
                },
            )
            .map(SettingsMenuMessage::WindowListSettings),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.launcher_settings_group.state.key.clone(),
                self.launcher_settings_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || {
                    self.launcher_settings_group
                        .rows_view(config, clock, layout)
                },
            )
            .map(SettingsMenuMessage::LauncherSettings),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.urgency_sounds_group.state.key.clone(),
                self.urgency_sounds_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || self.urgency_sounds_group.rows_view(config, clock, layout),
            )
            .map(SettingsMenuMessage::UrgencySounds),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.category_sounds_group.state.key.clone(),
                self.category_sounds_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || self.category_sounds_group.rows_view(config, clock, layout),
            )
            .map(SettingsMenuMessage::CategorySounds),
        ))
        .collect()
    }
}
