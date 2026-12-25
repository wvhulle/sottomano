use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::{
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
    window_list::{
        WindowRowLayout, WindowTitleLength, window_preferences::WindowPreferenceMessage,
        workspace_window_rows::WindowList,
    },
};
use sottomano_toml_config::Config;

use crate::settings_menu::settings_group_header::{settings_group_header, settings_panel_strip};

const WINDOW_ROW_LAYOUT_NAME: &str = "Group windows by directory";
const WINDOW_TITLE_LENGTH_NAME: &str = "Cap window titles";

#[derive(Debug, Clone)]
pub enum WindowListSettingsMessage {
    RowLayout(SwitchRowMessage),
    TitleLength(SwitchRowMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for WindowListSettingsMessage {
    fn from(message: NodeStateMessage) -> Self {
        WindowListSettingsMessage::State(message)
    }
}

pub struct WindowListSettingsGroup {
    pub window_row_layout: SettingSwitchRow<WindowRowLayout>,
    pub window_title_length: SettingSwitchRow<WindowTitleLength>,
    pub state: GroupState,
}

impl Default for WindowListSettingsGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::WindowListSettings,
        ));
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            window_row_layout: SettingSwitchRow {
                name: WINDOW_ROW_LAYOUT_NAME,
                glyph: |_| Phosphor::Folders(Weight::Regular),
                presses: SwitchPresses {
                    turning_on: "enclose neighbouring windows from one directory under one heading",
                    turning_off: "show every window on its own with its directory",
                },
                state: row_state(WINDOW_ROW_LAYOUT_NAME),
            },
            window_title_length: SettingSwitchRow {
                name: WINDOW_TITLE_LENGTH_NAME,
                glyph: |_| Phosphor::Scissors(Weight::Regular),
                presses: SwitchPresses {
                    turning_on: "cut long window titles off at the configured width",
                    turning_off: "show every window title in full",
                },
                state: row_state(WINDOW_TITLE_LENGTH_NAME),
            },
            state,
        }
    }
}

impl WindowListSettingsGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::WindowListSettings.title())
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        window_list: &WindowList,
    ) -> Vec<MenuItem<'node, WindowListSettingsMessage>> {
        let place = DrawPlacement::MenuRow(layout);
        vec![
            self.window_row_layout.state.menu_item(
                self.window_row_layout
                    .view(
                        config,
                        clock,
                        place,
                        SwitchRowFromParent {
                            setting: window_list.row_layout,
                            origin: SettingOrigin::Unthemed,
                        },
                        &self.state,
                    )
                    .map(WindowListSettingsMessage::RowLayout),
                &self.state,
            ),
            self.window_title_length.state.menu_item(
                self.window_title_length
                    .view(
                        config,
                        clock,
                        place,
                        SwitchRowFromParent {
                            setting: window_list.title_length,
                            origin: SettingOrigin::Unthemed,
                        },
                        &self.state,
                    )
                    .map(WindowListSettingsMessage::TitleLength),
                &self.state,
            ),
        ]
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        window_list: &WindowList,
        clock: Clock,
    ) -> Option<HoverCard> {
        match row {
            name if *name == self.window_row_layout.name() => {
                Some(self.window_row_layout.hover_card(
                    config,
                    clock,
                    SwitchRowFromParent {
                        setting: window_list.row_layout,
                        origin: SettingOrigin::Unthemed,
                    },
                    &self.state,
                ))
            }
            name if *name == self.window_title_length.name() => {
                Some(self.window_title_length.hover_card(
                    config,
                    clock,
                    SwitchRowFromParent {
                        setting: window_list.title_length,
                        origin: SettingOrigin::Unthemed,
                    },
                    &self.state,
                ))
            }
            _ => None,
        }
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<WindowListSettingsMessage> {
        NodeAction::Batch(vec![
            self.window_row_layout
                .update(
                    SwitchRowMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(WindowListSettingsMessage::RowLayout),
            self.window_title_length
                .update(
                    SwitchRowMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(WindowListSettingsMessage::TitleLength),
        ])
    }

    fn pinned_rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        window_list: &'node WindowList,
    ) -> Vec<Element<'node, WindowListSettingsMessage>> {
        let place = DrawPlacement::PanelItem;
        pinned_view(
            self.window_row_layout.state.effective_pin(&self.state),
            || {
                self.window_row_layout
                    .view(
                        config,
                        clock,
                        place,
                        SwitchRowFromParent {
                            setting: window_list.row_layout,
                            origin: SettingOrigin::Unthemed,
                        },
                        &self.state,
                    )
                    .map(WindowListSettingsMessage::RowLayout)
            },
        )
        .into_iter()
        .chain(pinned_view(
            self.window_title_length.state.effective_pin(&self.state),
            || {
                self.window_title_length
                    .view(
                        config,
                        clock,
                        place,
                        SwitchRowFromParent {
                            setting: window_list.title_length,
                            origin: SettingOrigin::Unthemed,
                        },
                        &self.state,
                    )
                    .map(WindowListSettingsMessage::TitleLength)
            },
        ))
        .collect()
    }
}

impl PanelNode for WindowListSettingsGroup {
    type Message = WindowListSettingsMessage;
    type FromParent<'parent> = &'parent WindowList;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, WindowListSettingsMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => {
                settings_group_header(
                    config,
                    layout,
                    &self.name(),
                    Phosphor::Folders(Weight::Regular).into(),
                    self.state.toggles(config, []),
                )
            }
            DrawPlacement::PanelItem => settings_panel_strip(
                config,
                Phosphor::Folders(Weight::Regular).into(),
                &self.state,
                self.pinned_rows_view(config, clock, from_parent),
            ),
            DrawPlacement::Handle(_) => IconGlyph::from(Phosphor::Folders(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
        }
    }

    fn update(
        &mut self,
        message: WindowListSettingsMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<WindowListSettingsMessage> {
        match message {
            WindowListSettingsMessage::RowLayout(SwitchRowMessage::Pressed) => NodeAction::Shell(
                ShellRequest::WindowPreference(WindowPreferenceMessage::ToggleRowLayout),
            ),
            WindowListSettingsMessage::TitleLength(SwitchRowMessage::Pressed) => NodeAction::Shell(
                ShellRequest::WindowPreference(WindowPreferenceMessage::ToggleTitleLength),
            ),
            WindowListSettingsMessage::RowLayout(message) => self
                .window_row_layout
                .update(message, config, clock, &self.state)
                .map(WindowListSettingsMessage::RowLayout),
            WindowListSettingsMessage::TitleLength(message) => self
                .window_title_length
                .update(message, config, clock, &self.state)
                .map(WindowListSettingsMessage::TitleLength),
            WindowListSettingsMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            WindowListSettingsMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
