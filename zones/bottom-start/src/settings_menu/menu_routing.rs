use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription, Task,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, CascadeGroup, DrawPlacement, Liveness, NodeAction, NodeStateMessage, PanelNode,
    change_groups, panel_node::PanelNode as IndexedNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    menu_handles::{menu_group_keys::SettingsGroupKey, node_key::NodeKey},
};
use sottomano_toml_config::Config;

use super::{
    SettingsInput, SettingsMenu, SettingsParentState,
    launcher_settings_group::{LauncherSettingsMessage, launcher_options::LauncherOptions},
    notification_popups_group::NotificationPopupsMessage,
    notification_sounds_group::NotificationSoundsMessage,
    panels_group::{PanelsMessage, panel_settings::PanelSettings},
    screen_edge_group::{ScreenEdgeMessage, screen_edge_settings::ScreenEdgeSettings},
    sidebar_settings_group::SidebarSettingsMessage,
    theme_group::{ThemeGroup, ThemeGroupMessage},
    tooltips_group::TooltipsMessage,
    window_list_settings_group::WindowListSettingsMessage,
    windows_group::{WindowsMessage, window_styling_controls::WindowStylingControls},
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

impl SettingsMenu {
    pub fn load() -> Task<SettingsMenuMessage> {
        Task::batch([
            ThemeGroup::load().map(SettingsMenuMessage::Theme),
            ScreenEdgeSettings::load().map(SettingsMenuMessage::ScreenEdge),
            PanelSettings::load().map(SettingsMenuMessage::Panels),
            WindowStylingControls::load().map(SettingsMenuMessage::Windows),
            LauncherOptions::load().map(SettingsMenuMessage::LauncherSettings),
        ])
    }

    const fn input<'menu>(
        &'menu self,
        parent_state: SettingsParentState<'menu>,
        config: &'menu Config,
    ) -> SettingsInput<'menu> {
        SettingsInput {
            shell_settings: &self.shell_settings,
            parent_state,
            config,
        }
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        parent_state: SettingsParentState<'node>,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, SettingsMenuMessage>> {
        self.group_cascades(
            self.input(parent_state, config),
            config,
            clock,
            layout,
            open_submenus,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
        parent_state: SettingsParentState<'_>,
    ) -> Option<HoverCard> {
        match self.group_card(key, self.input(parent_state, config), config, clock) {
            CardOffer::Card(hover_card) => Some(hover_card),
            CardOffer::NoCard => None,
        }
    }

    fn close_hidden_sliders(&mut self, group: SettingsGroupKey) {
        if self[group].menu_reading_liveness() != Liveness::Open {
            self.shell_settings.close_sliders(group);
        }
    }
}

impl PanelNode for SettingsMenu {
    type Message = SettingsMenuMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = SettingsParentState<'parent>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        (): (),
        parent_state: SettingsParentState<'node>,
    ) -> Element<'node, SettingsMenuMessage> {
        let input = self.input(parent_state, config);
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => {
                Column::with_children(self.group_views(
                    input,
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                ))
                .into()
            }
            DrawPlacement::PanelItem => {
                Row::with_children(self.group_views(input, config, clock, placement)).into()
            }
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: SettingsMenuMessage,
        config: &Config,
        clock: Clock,
        parent_state: SettingsParentState<'_>,
    ) -> NodeAction<SettingsMenuMessage> {
        let input = SettingsInput {
            shell_settings: &self.shell_settings,
            parent_state,
            config,
        };
        let key = match &message {
            SettingsMenuMessage::Theme(_) => SettingsGroupKey::Theme,
            SettingsMenuMessage::Panels(_) => SettingsGroupKey::Panels,
            SettingsMenuMessage::WindowListSettings(_) => SettingsGroupKey::WindowListSettings,
            SettingsMenuMessage::SidebarSettings(_) => SettingsGroupKey::SidebarSettings,
            SettingsMenuMessage::NotificationPopups(_) => SettingsGroupKey::NotificationPopups,
            SettingsMenuMessage::UrgencySounds(_) => SettingsGroupKey::UrgencySounds,
            SettingsMenuMessage::CategorySounds(_) => SettingsGroupKey::CategorySounds,
            SettingsMenuMessage::Tooltips(_) => SettingsGroupKey::Tooltips,
            SettingsMenuMessage::Windows(_) => SettingsGroupKey::Windows,
            SettingsMenuMessage::ScreenEdge(_) => SettingsGroupKey::ScreenEdge,
            SettingsMenuMessage::LauncherSettings(_) => SettingsGroupKey::LauncherSettings,
            SettingsMenuMessage::Shared(shared) => {
                let changed = change_groups(&mut self.groups, |key, group| {
                    group.state_changed(key, shared.clone(), input, config, clock)
                });
                let group_keys: Vec<_> = self.child_keys().collect();
                group_keys
                    .into_iter()
                    .for_each(|group| self.close_hidden_sliders(group));
                return changed;
            }
        };
        let grouped = match self.groups.get_mut(&key) {
            Some(group) => group.update(key, message.clone(), input, config, clock),
            None => NodeAction::None,
        };
        if let SettingsMenuMessage::Panels(PanelsMessage::State(_))
        | SettingsMenuMessage::SidebarSettings(SidebarSettingsMessage::State(_))
        | SettingsMenuMessage::NotificationPopups(NotificationPopupsMessage::State(_))
        | SettingsMenuMessage::Tooltips(TooltipsMessage::State(_))
        | SettingsMenuMessage::Windows(WindowsMessage::State(_))
        | SettingsMenuMessage::ScreenEdge(ScreenEdgeMessage::State(_)) = &message
        {
            self.close_hidden_sliders(key);
        }
        NodeAction::Batch(vec![grouped, self.shell_settings.update(message)])
    }

    fn subscription(
        &self,
        config: &Config,
        parent_state: SettingsParentState<'_>,
    ) -> Subscription<SettingsMenuMessage> {
        self.group_subscriptions(self.input(parent_state, config), config)
    }
}
