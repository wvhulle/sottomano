use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::{
    app_launcher_menu::{
        AppLauncherMenu, AppLauncherMessage,
        launcher_options::{CategoryAppOrder, OpenAppListing},
    },
    group_indicators::{
        node_tree::{
            CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
            PanelNode,
        },
        toggle_control::SwitchPresses,
    },
    menu_update::ShellRequest,
    setting_rows::{
        SettingOrigin, pinned_view,
        setting_switch_row::{SettingSwitchRow, SwitchRowFromParent, SwitchRowMessage},
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
};
use sottomano_toml_config::Config;

use crate::settings_menu::settings_group_header::{settings_group_header, settings_panel_strip};

const HIDE_OPEN_APPS_NAME: &str = "Hide apps already open";
const SORT_BY_USAGE_NAME: &str = "Sort categories by usage";

#[derive(Debug, Clone)]
pub enum LauncherSettingsMessage {
    HideOpenApps(SwitchRowMessage),
    SortByUsage(SwitchRowMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for LauncherSettingsMessage {
    fn from(message: NodeStateMessage) -> Self {
        LauncherSettingsMessage::State(message)
    }
}

pub struct LauncherSettingsGroup {
    pub hide_open_apps: SettingSwitchRow<OpenAppListing>,
    pub sort_by_usage: SettingSwitchRow<CategoryAppOrder>,
    pub state: GroupState,
}

impl Default for LauncherSettingsGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::LauncherSettings,
        ));
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            hide_open_apps: SettingSwitchRow {
                name: HIDE_OPEN_APPS_NAME,
                glyph: |_| Phosphor::EyeSlash(Weight::Regular),
                state: row_state(HIDE_OPEN_APPS_NAME),
                presses: SwitchPresses {
                    turning_on: "leave out frequent apps with a window on this workspace",
                    turning_off: "list frequent apps even with a window on this workspace",
                },
            },
            sort_by_usage: SettingSwitchRow {
                name: SORT_BY_USAGE_NAME,
                glyph: |_| Phosphor::SortAscending(Weight::Regular),
                state: row_state(SORT_BY_USAGE_NAME),
                presses: SwitchPresses {
                    turning_on: "list the most launched apps first in each category",
                    turning_off: "list the apps in each category alphabetically",
                },
            },
            state,
        }
    }
}

impl LauncherSettingsGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::LauncherSettings.title())
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        app_launcher_menu: &AppLauncherMenu,
    ) -> Vec<MenuItem<'node, LauncherSettingsMessage>> {
        let place = DrawPlacement::MenuRow(layout);
        vec![
            self.hide_open_apps.state.menu_item(
                self.hide_open_apps
                    .view(
                        config,
                        clock,
                        place,
                        SwitchRowFromParent {
                            setting: app_launcher_menu.open_app_listing,
                            origin: SettingOrigin::Unthemed,
                        },
                        &self.state,
                    )
                    .map(LauncherSettingsMessage::HideOpenApps),
                &self.state,
            ),
            self.sort_by_usage.state.menu_item(
                self.sort_by_usage
                    .view(
                        config,
                        clock,
                        place,
                        SwitchRowFromParent {
                            setting: app_launcher_menu.category_app_order,
                            origin: SettingOrigin::Unthemed,
                        },
                        &self.state,
                    )
                    .map(LauncherSettingsMessage::SortByUsage),
                &self.state,
            ),
        ]
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        app_launcher_menu: &AppLauncherMenu,
        clock: Clock,
    ) -> Option<HoverCard> {
        match row {
            name if *name == self.hide_open_apps.name() => Some(self.hide_open_apps.hover_card(
                config,
                clock,
                SwitchRowFromParent {
                    setting: app_launcher_menu.open_app_listing,
                    origin: SettingOrigin::Unthemed,
                },
                &self.state,
            )),
            name if *name == self.sort_by_usage.name() => Some(self.sort_by_usage.hover_card(
                config,
                clock,
                SwitchRowFromParent {
                    setting: app_launcher_menu.category_app_order,
                    origin: SettingOrigin::Unthemed,
                },
                &self.state,
            )),
            _ => None,
        }
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<LauncherSettingsMessage> {
        NodeAction::Batch(vec![
            self.hide_open_apps
                .update(
                    SwitchRowMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(LauncherSettingsMessage::HideOpenApps),
            self.sort_by_usage
                .update(
                    SwitchRowMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(LauncherSettingsMessage::SortByUsage),
        ])
    }
}

impl LauncherSettingsGroup {
    fn pinned_rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        app_launcher_menu: &'node AppLauncherMenu,
    ) -> Vec<Element<'node, LauncherSettingsMessage>> {
        let place = DrawPlacement::PanelItem;
        pinned_view(self.hide_open_apps.state.effective_pin(&self.state), || {
            self.hide_open_apps
                .view(
                    config,
                    clock,
                    place,
                    SwitchRowFromParent {
                        setting: app_launcher_menu.open_app_listing,
                        origin: SettingOrigin::Unthemed,
                    },
                    &self.state,
                )
                .map(LauncherSettingsMessage::HideOpenApps)
        })
        .into_iter()
        .chain(pinned_view(
            self.sort_by_usage.state.effective_pin(&self.state),
            || {
                self.sort_by_usage
                    .view(
                        config,
                        clock,
                        place,
                        SwitchRowFromParent {
                            setting: app_launcher_menu.category_app_order,
                            origin: SettingOrigin::Unthemed,
                        },
                        &self.state,
                    )
                    .map(LauncherSettingsMessage::SortByUsage)
            },
        ))
        .collect()
    }
}

impl PanelNode for LauncherSettingsGroup {
    type Message = LauncherSettingsMessage;
    type FromParent<'parent> = &'parent AppLauncherMenu;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, LauncherSettingsMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => {
                settings_group_header(
                    config,
                    layout,
                    &self.name(),
                    Phosphor::SquaresFour(Weight::Regular).into(),
                    self.state.toggles(config, []),
                )
            }
            DrawPlacement::PanelItem => settings_panel_strip(
                config,
                Phosphor::SquaresFour(Weight::Regular).into(),
                &self.state,
                self.pinned_rows_view(config, clock, from_parent),
            ),
            DrawPlacement::Handle(_) => IconGlyph::from(Phosphor::SquaresFour(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
        }
    }

    fn update(
        &mut self,
        message: LauncherSettingsMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<LauncherSettingsMessage> {
        match message {
            LauncherSettingsMessage::HideOpenApps(SwitchRowMessage::Pressed) => NodeAction::Shell(
                ShellRequest::AppLauncher(AppLauncherMessage::ToggleHideOpenApps),
            ),
            LauncherSettingsMessage::SortByUsage(SwitchRowMessage::Pressed) => NodeAction::Shell(
                ShellRequest::AppLauncher(AppLauncherMessage::ToggleSortByUsage),
            ),
            LauncherSettingsMessage::HideOpenApps(message) => self
                .hide_open_apps
                .update(message, config, clock, &self.state)
                .map(LauncherSettingsMessage::HideOpenApps),
            LauncherSettingsMessage::SortByUsage(message) => self
                .sort_by_usage
                .update(message, config, clock, &self.state)
                .map(LauncherSettingsMessage::SortByUsage),
            LauncherSettingsMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            LauncherSettingsMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
