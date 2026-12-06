use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription, Task,
    widget::{Column, Row, Space},
};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::Config;

use super::{
    SettingsMenu, SettingsMenuInput,
    appearance_presets_group::{AppearancePresetsInput, AppearancePresetsMessage},
    compositor_styling_group::CompositorStylingMessage,
    launcher_settings_group::{LauncherSettingsInput, LauncherSettingsMessage},
    notification_settings_group::{
        NotificationSettingsGroup, NotificationSettingsInput, NotificationSettingsMessage,
    },
    panel_settings_group::{PanelSettingsGroup, PanelSettingsInput, PanelSettingsMessage},
    screen_edge_group::{ScreenEdgeGroup, ScreenEdgeMessage},
    sidebar_settings_group::{SidebarSettingsGroup, SidebarSettingsInput, SidebarSettingsMessage},
    tooltip_settings_group::{TooltipSettingsGroup, TooltipSettingsMessage},
};
use crate::group_indicators::node_tree::{
    CascadeGroup, NodeAction, NodePlace, NodeStateMessage, PanelNode,
};

#[derive(Debug, Clone)]
pub enum SettingsMenuMessage {
    AppearancePresets(AppearancePresetsMessage),
    PanelSettings(PanelSettingsMessage),
    SidebarSettings(SidebarSettingsMessage),
    NotificationSettings(NotificationSettingsMessage),
    TooltipSettings(TooltipSettingsMessage),
    CompositorStyling(CompositorStylingMessage),
    ScreenEdge(ScreenEdgeMessage),
    LauncherSettings(LauncherSettingsMessage),
    Shared(NodeStateMessage),
}

impl PanelNode for SettingsMenu {
    type Message = SettingsMenuMessage;
    type Input<'input> = SettingsMenuInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: SettingsMenuInput<'node>,
    ) -> Element<'node, SettingsMenuMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => Column::with_children(
                self.group_views(config, clock, input, NodePlace::MenuHeader(layout)),
            )
            .into(),
            NodePlace::PanelItem => {
                Row::with_children(self.group_views(config, clock, input, NodePlace::PanelItem))
                    .into()
            }
            NodePlace::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: SettingsMenuMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SettingsMenuMessage> {
        match message {
            SettingsMenuMessage::AppearancePresets(message) => self
                .appearance_presets_group
                .update(message, config, clock)
                .map(SettingsMenuMessage::AppearancePresets),
            SettingsMenuMessage::PanelSettings(message) => self
                .panel_settings_group
                .update(message, config, clock)
                .map(SettingsMenuMessage::PanelSettings),
            SettingsMenuMessage::SidebarSettings(message) => self
                .sidebar_settings_group
                .update(message, config, clock)
                .map(SettingsMenuMessage::SidebarSettings),
            SettingsMenuMessage::NotificationSettings(message) => self
                .notification_settings_group
                .update(message, config, clock)
                .map(SettingsMenuMessage::NotificationSettings),
            SettingsMenuMessage::TooltipSettings(message) => self
                .tooltip_settings_group
                .update(message, config, clock)
                .map(SettingsMenuMessage::TooltipSettings),
            SettingsMenuMessage::CompositorStyling(message) => self
                .compositor_styling_group
                .update(message, config, clock)
                .map(SettingsMenuMessage::CompositorStyling),
            SettingsMenuMessage::ScreenEdge(message) => self
                .screen_edge_group
                .update(message, config, clock)
                .map(SettingsMenuMessage::ScreenEdge),
            SettingsMenuMessage::LauncherSettings(message) => self
                .launcher_settings_group
                .update(message, config, clock)
                .map(SettingsMenuMessage::LauncherSettings),
            SettingsMenuMessage::Shared(shared) => {
                let restore = || shared.clone();
                NodeAction::Batch(
                    [
                        SettingsMenuMessage::AppearancePresets(AppearancePresetsMessage::State(
                            restore(),
                        )),
                        SettingsMenuMessage::PanelSettings(PanelSettingsMessage::State(restore())),
                        SettingsMenuMessage::SidebarSettings(SidebarSettingsMessage::State(
                            restore(),
                        )),
                        SettingsMenuMessage::NotificationSettings(
                            NotificationSettingsMessage::State(restore()),
                        ),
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
                    .map(|restoring| self.update(restoring, config, clock))
                    .collect(),
                )
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<SettingsMenuMessage> {
        Subscription::batch([
            self.appearance_presets_group
                .subscription(config)
                .map(SettingsMenuMessage::AppearancePresets),
            self.panel_settings_group
                .subscription(config)
                .map(SettingsMenuMessage::PanelSettings),
            self.sidebar_settings_group
                .subscription(config)
                .map(SettingsMenuMessage::SidebarSettings),
            self.notification_settings_group
                .subscription(config)
                .map(SettingsMenuMessage::NotificationSettings),
            self.tooltip_settings_group
                .subscription(config)
                .map(SettingsMenuMessage::TooltipSettings),
            self.compositor_styling_group
                .subscription(config)
                .map(SettingsMenuMessage::CompositorStyling),
            self.screen_edge_group
                .subscription(config)
                .map(SettingsMenuMessage::ScreenEdge),
            self.launcher_settings_group
                .subscription(config)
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
        input: SettingsMenuInput<'node>,
    ) -> Vec<CascadeGroup<'node, SettingsMenuMessage>> {
        std::iter::once(
            CascadeGroup {
                identity: self.appearance_presets_group.state.identity.clone(),
                header: self.appearance_presets_group.view(
                    config,
                    clock,
                    AppearancePresetsInput {
                        current: input.shell_appearance,
                        place: NodePlace::MenuHeader(layout),
                    },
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
        .chain(std::iter::once(
            CascadeGroup {
                identity: self.panel_settings_group.state.identity.clone(),
                header: self.panel_settings_group.view(
                    config,
                    clock,
                    PanelSettingsInput {
                        window_list: input.window_list,
                        place: NodePlace::MenuHeader(layout),
                    },
                ),
                rows: self
                    .panel_settings_group
                    .rows_view(config, clock, layout, input.window_list),
            }
            .map(SettingsMenuMessage::PanelSettings),
        ))
        .chain(std::iter::once(
            CascadeGroup {
                identity: self.sidebar_settings_group.state.identity.clone(),
                header: self.sidebar_settings_group.view(
                    config,
                    clock,
                    SidebarSettingsInput {
                        workspace_switcher: input.workspace_switcher,
                        place: NodePlace::MenuHeader(layout),
                    },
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
        .chain(std::iter::once(
            CascadeGroup {
                identity: self.notification_settings_group.state.identity.clone(),
                header: self.notification_settings_group.view(
                    config,
                    clock,
                    NotificationSettingsInput {
                        toast_arrangement: input.toast_arrangement,
                        place: NodePlace::MenuHeader(layout),
                    },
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
        .chain(std::iter::once(
            CascadeGroup {
                identity: self.compositor_styling_group.state.identity.clone(),
                header: self.compositor_styling_group.view(
                    config,
                    clock,
                    NodePlace::MenuHeader(layout),
                ),
                rows: self
                    .compositor_styling_group
                    .rows_view(config, clock, layout),
            }
            .map(SettingsMenuMessage::CompositorStyling),
        ))
        .chain(std::iter::once(
            CascadeGroup {
                identity: self.screen_edge_group.state.identity.clone(),
                header: self
                    .screen_edge_group
                    .view(config, clock, NodePlace::MenuHeader(layout)),
                rows: self.screen_edge_group.rows_view(config, clock, layout),
            }
            .map(SettingsMenuMessage::ScreenEdge),
        ))
        .chain(std::iter::once(
            CascadeGroup {
                identity: self.tooltip_settings_group.state.identity.clone(),
                header: self.tooltip_settings_group.view(
                    config,
                    clock,
                    NodePlace::MenuHeader(layout),
                ),
                rows: self.tooltip_settings_group.rows_view(config, clock, layout),
            }
            .map(SettingsMenuMessage::TooltipSettings),
        ))
        .chain(std::iter::once(
            CascadeGroup {
                identity: self.launcher_settings_group.state.identity.clone(),
                header: self.launcher_settings_group.view(
                    config,
                    clock,
                    LauncherSettingsInput {
                        app_launcher_menu: input.app_launcher_menu,
                        place: NodePlace::MenuHeader(layout),
                    },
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
