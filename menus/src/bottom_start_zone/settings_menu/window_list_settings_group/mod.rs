use corredo::{
    popovers::{MenuItem, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    window_list::{
        WindowRowLayout, WindowTitleLength, window_preferences::WindowPreferenceMessage,
        workspace_window_rows::WindowList,
    },
};
use sottomano_toml_config::Config;

use crate::{
    bottom_start_zone::settings_menu::{
        setting_switch_row::{SettingSwitchRow, SwitchRowInput, SwitchRowMessage},
        settings_group_header::{pinned_view, settings_group_header, settings_panel_strip},
    },
    group_indicators::{
        node_tree::{
            CardedNode, GroupState, IndicatorState, NodeAction, NodePlace, NodeStateMessage,
            PanelNode, PlacedReading,
        },
        toggle_control::SwitchPresses,
    },
    panel_menus::menu_update::ShellRequest,
};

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
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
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
        let place = NodePlace::MenuRow(layout);
        vec![
            self.window_row_layout.state.menu_item(
                self.window_row_layout
                    .view(
                        config,
                        clock,
                        SwitchRowInput {
                            setting: window_list.row_layout,
                            place,
                        },
                    )
                    .map(WindowListSettingsMessage::RowLayout),
            ),
            self.window_title_length.state.menu_item(
                self.window_title_length
                    .view(
                        config,
                        clock,
                        SwitchRowInput {
                            setting: window_list.title_length,
                            place,
                        },
                    )
                    .map(WindowListSettingsMessage::TitleLength),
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
                    SwitchRowInput {
                        setting: window_list.row_layout,
                        place: NodePlace::PanelItem,
                    },
                ))
            }
            name if *name == self.window_title_length.name() => {
                Some(self.window_title_length.hover_card(
                    config,
                    clock,
                    SwitchRowInput {
                        setting: window_list.title_length,
                        place: NodePlace::PanelItem,
                    },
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
                .update(SwitchRowMessage::State(message.clone()), config, clock)
                .map(WindowListSettingsMessage::RowLayout),
            self.window_title_length
                .update(SwitchRowMessage::State(message.clone()), config, clock)
                .map(WindowListSettingsMessage::TitleLength),
        ])
    }

    fn pinned_rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        window_list: &'node WindowList,
    ) -> Vec<Element<'node, WindowListSettingsMessage>> {
        let place = NodePlace::PanelItem;
        pinned_view(self.window_row_layout.state.effective_pin(), || {
            self.window_row_layout
                .view(
                    config,
                    clock,
                    SwitchRowInput {
                        setting: window_list.row_layout,
                        place,
                    },
                )
                .map(WindowListSettingsMessage::RowLayout)
        })
        .into_iter()
        .chain(pinned_view(
            self.window_title_length.state.effective_pin(),
            || {
                self.window_title_length
                    .view(
                        config,
                        clock,
                        SwitchRowInput {
                            setting: window_list.title_length,
                            place,
                        },
                    )
                    .map(WindowListSettingsMessage::TitleLength)
            },
        ))
        .collect()
    }
}

impl PanelNode for WindowListSettingsGroup {
    type Message = WindowListSettingsMessage;
    type Input<'input> = PlacedReading<'input, WindowList>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: PlacedReading<'node, WindowList>,
    ) -> Element<'node, WindowListSettingsMessage> {
        match input.place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => settings_group_header(
                config,
                layout,
                &self.name(),
                Phosphor::Folders(Weight::Regular).into(),
                self.state.toggles(config, MenuRowEmphasis::Plain),
            ),
            NodePlace::PanelItem => settings_panel_strip(
                config,
                Phosphor::Folders(Weight::Regular).into(),
                &self.state,
                self.pinned_rows_view(config, clock, input.reading),
            ),
            NodePlace::Handle(_) => IconGlyph::from(Phosphor::Folders(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
        }
    }

    fn update(
        &mut self,
        message: WindowListSettingsMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<WindowListSettingsMessage> {
        match message {
            WindowListSettingsMessage::RowLayout(SwitchRowMessage::Pressed) => NodeAction::Shell(
                ShellRequest::WindowPreference(WindowPreferenceMessage::ToggleRowLayout),
            ),
            WindowListSettingsMessage::TitleLength(SwitchRowMessage::Pressed) => {
                NodeAction::Shell(ShellRequest::WindowPreference(
                    WindowPreferenceMessage::ToggleTitleLength,
                ))
            }
            WindowListSettingsMessage::RowLayout(message) => self
                .window_row_layout
                .update(message, config, clock)
                .map(WindowListSettingsMessage::RowLayout),
            WindowListSettingsMessage::TitleLength(message) => self
                .window_title_length
                .update(message, config, clock)
                .map(WindowListSettingsMessage::TitleLength),
            WindowListSettingsMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            WindowListSettingsMessage::State(message) => {
                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.forward_to_rows(&inherit, config, clock)])
            }
        }
    }
}
