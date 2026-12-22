use std::iter;

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription, Task,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode,
};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::Config;

use super::{
    SettingsMenu, SettingsMenuFromParent,
    appearance_presets_group::{AppearancePresetsFromParent, AppearancePresetsMessage},
    compositor_styling_group::CompositorStylingMessage,
    launcher_settings_group::LauncherSettingsMessage,
    notification_settings_group::{
        NotificationSettingsFromParent, NotificationSettingsGroup, NotificationSettingsMessage,
    },
    notification_sounds_group::NotificationSoundsMessage,
    panel_settings_group::{PanelSettingsGroup, PanelSettingsMessage},
    screen_edge_group::{ScreenEdgeGroup, ScreenEdgeMessage},
    sidebar_settings_group::{SidebarSettingsGroup, SidebarSettingsMessage},
    tooltip_settings_group::{TooltipSettingsGroup, TooltipSettingsMessage},
    window_list_settings_group::WindowListSettingsMessage,
};

#[derive(Debug, Clone)]
pub enum SettingsMenuMessage {
    AppearancePresets(AppearancePresetsMessage),
    PanelSettings(PanelSettingsMessage),
    WindowListSettings(WindowListSettingsMessage),
    SidebarSettings(SidebarSettingsMessage),
    NotificationSettings(NotificationSettingsMessage),
    UrgencySounds(NotificationSoundsMessage),
    CategorySounds(NotificationSoundsMessage),
    TooltipSettings(TooltipSettingsMessage),
    CompositorStyling(CompositorStylingMessage),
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
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => {
                Column::with_children(self.group_views(
                    config,
                    clock,
                    from_parent,
                    DrawPlacement::MenuHeader(layout),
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
            SettingsMenuMessage::AppearancePresets(message) => self
                .appearance_presets_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::AppearancePresets),
            SettingsMenuMessage::PanelSettings(message) => self
                .panel_settings_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::PanelSettings),
            SettingsMenuMessage::WindowListSettings(message) => self
                .window_list_settings_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::WindowListSettings),
            SettingsMenuMessage::SidebarSettings(message) => self
                .sidebar_settings_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::SidebarSettings),
            SettingsMenuMessage::NotificationSettings(message) => self
                .notification_settings_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::NotificationSettings),
            SettingsMenuMessage::UrgencySounds(message) => self
                .urgency_sounds_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::UrgencySounds),
            SettingsMenuMessage::CategorySounds(message) => self
                .category_sounds_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::CategorySounds),
            SettingsMenuMessage::TooltipSettings(message) => self
                .tooltip_settings_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::TooltipSettings),
            SettingsMenuMessage::CompositorStyling(message) => self
                .compositor_styling_group
                .update(message, config, clock, ())
                .map(SettingsMenuMessage::CompositorStyling),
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
                        SettingsMenuMessage::AppearancePresets(AppearancePresetsMessage::State(
                            restore(),
                        )),
                        SettingsMenuMessage::PanelSettings(PanelSettingsMessage::State(restore())),
                        SettingsMenuMessage::WindowListSettings(WindowListSettingsMessage::State(
                            restore(),
                        )),
                        SettingsMenuMessage::SidebarSettings(SidebarSettingsMessage::State(
                            restore(),
                        )),
                        SettingsMenuMessage::NotificationSettings(
                            NotificationSettingsMessage::State(restore()),
                        ),
                        SettingsMenuMessage::UrgencySounds(NotificationSoundsMessage::State(
                            restore(),
                        )),
                        SettingsMenuMessage::CategorySounds(NotificationSoundsMessage::State(
                            restore(),
                        )),
                        SettingsMenuMessage::TooltipSettings(TooltipSettingsMessage::State(
                            restore(),
                        )),
                        SettingsMenuMessage::CompositorStyling(CompositorStylingMessage::State(
                            restore(),
                        )),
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
            self.appearance_presets_group
                .subscription(config, ())
                .map(SettingsMenuMessage::AppearancePresets),
            self.panel_settings_group
                .subscription(config, ())
                .map(SettingsMenuMessage::PanelSettings),
            self.window_list_settings_group
                .subscription(config, ())
                .map(SettingsMenuMessage::WindowListSettings),
            self.sidebar_settings_group
                .subscription(config, ())
                .map(SettingsMenuMessage::SidebarSettings),
            self.notification_settings_group
                .subscription(config, ())
                .map(SettingsMenuMessage::NotificationSettings),
            self.urgency_sounds_group
                .subscription(config, ())
                .map(SettingsMenuMessage::UrgencySounds),
            self.category_sounds_group
                .subscription(config, ())
                .map(SettingsMenuMessage::CategorySounds),
            self.tooltip_settings_group
                .subscription(config, ())
                .map(SettingsMenuMessage::TooltipSettings),
            self.compositor_styling_group
                .subscription(config, ())
                .map(SettingsMenuMessage::CompositorStyling),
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
            PanelSettingsGroup::load().map(SettingsMenuMessage::PanelSettings),
            SidebarSettingsGroup::load().map(SettingsMenuMessage::SidebarSettings),
            NotificationSettingsGroup::load().map(SettingsMenuMessage::NotificationSettings),
            TooltipSettingsGroup::load().map(SettingsMenuMessage::TooltipSettings),
            self.compositor_styling_group
                .load()
                .map(SettingsMenuMessage::CompositorStyling),
            ScreenEdgeGroup::load().map(SettingsMenuMessage::ScreenEdge),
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
    ) -> Vec<CascadeGroup<'node, SettingsMenuMessage>> {
        iter::once(
            CascadeGroup {
                identity: self.appearance_presets_group.state.identity.clone(),
                header: self.appearance_presets_group.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    AppearancePresetsFromParent {
                        current: input.shell_appearance,
                    },
                    (),
                ),
                rows: self.appearance_presets_group.rows_view(
                    config,
                    clock,
                    layout,
                    input.shell_appearance,
                ),
            }
            .map(SettingsMenuMessage::AppearancePresets),
        )
        .chain(iter::once(
            CascadeGroup {
                identity: self.panel_settings_group.state.identity.clone(),
                header: self.panel_settings_group.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    (),
                    (),
                ),
                rows: self.panel_settings_group.rows_view(config, clock, layout),
            }
            .map(SettingsMenuMessage::PanelSettings),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.window_list_settings_group.state.identity.clone(),
                header: self.window_list_settings_group.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    input.window_list,
                    (),
                ),
                rows: self.window_list_settings_group.rows_view(
                    config,
                    clock,
                    layout,
                    input.window_list,
                ),
            }
            .map(SettingsMenuMessage::WindowListSettings),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.sidebar_settings_group.state.identity.clone(),
                header: self.sidebar_settings_group.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    input.workspace_switcher,
                    (),
                ),
                rows: self.sidebar_settings_group.rows_view(
                    config,
                    clock,
                    layout,
                    input.workspace_switcher,
                ),
            }
            .map(SettingsMenuMessage::SidebarSettings),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.notification_settings_group.state.identity.clone(),
                header: self.notification_settings_group.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    NotificationSettingsFromParent {
                        toast_arrangement: input.toast_arrangement,
                    },
                    (),
                ),
                rows: self.notification_settings_group.rows_view(
                    config,
                    clock,
                    layout,
                    input.toast_arrangement,
                ),
            }
            .map(SettingsMenuMessage::NotificationSettings),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.urgency_sounds_group.state.identity.clone(),
                header: self.urgency_sounds_group.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    (),
                    (),
                ),
                rows: self.urgency_sounds_group.rows_view(config, clock, layout),
            }
            .map(SettingsMenuMessage::UrgencySounds),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.category_sounds_group.state.identity.clone(),
                header: self.category_sounds_group.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    (),
                    (),
                ),
                rows: self.category_sounds_group.rows_view(config, clock, layout),
            }
            .map(SettingsMenuMessage::CategorySounds),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.compositor_styling_group.state.identity.clone(),
                header: self.compositor_styling_group.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    (),
                    (),
                ),
                rows: self
                    .compositor_styling_group
                    .rows_view(config, clock, layout),
            }
            .map(SettingsMenuMessage::CompositorStyling),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.screen_edge_group.state.identity.clone(),
                header: self.screen_edge_group.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    (),
                    (),
                ),
                rows: self.screen_edge_group.rows_view(config, clock, layout),
            }
            .map(SettingsMenuMessage::ScreenEdge),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.tooltip_settings_group.state.identity.clone(),
                header: self.tooltip_settings_group.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    (),
                    (),
                ),
                rows: self.tooltip_settings_group.rows_view(config, clock, layout),
            }
            .map(SettingsMenuMessage::TooltipSettings),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.launcher_settings_group.state.identity.clone(),
                header: self.launcher_settings_group.view(
                    config,
                    clock,
                    DrawPlacement::MenuHeader(layout),
                    input.app_launcher_menu,
                    (),
                ),
                rows: self.launcher_settings_group.rows_view(
                    config,
                    clock,
                    layout,
                    input.app_launcher_menu,
                ),
            }
            .map(SettingsMenuMessage::LauncherSettings),
        ))
        .collect()
    }
}
