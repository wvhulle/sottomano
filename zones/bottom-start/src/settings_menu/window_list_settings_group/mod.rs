use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState,
            HeadlineValue, IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures,
            NodeStateMessage, panel_node::PanelNode,
        },
        toggle_control::{SwitchPosition, SwitchPresses},
    },
    menu_update::ShellRequest,
    setting_indicators::{
        SettingMessage,
        setting_switch::{SettingSwitch, SwitchReading},
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::window_list_setting_indicators::WindowListIndicatorKey,
    window_list::{window_preferences::WindowPreferenceMessage, workspace_window_rows::WindowList},
};
use sottomano_toml_config::Config;

#[derive(Debug, Clone)]
pub enum WindowListSettingsMessage {
    Indicator(KeyedChildEvent<WindowListIndicatorKey, SettingMessage>),
    State(NodeStateMessage),
}

pub struct WindowListSettingsGroup {
    pub indicators: ChildNodes<WindowListSettingsGroup>,
    pub state: GroupState,
}

impl Default for WindowListSettingsGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(
            IndicatorGroupFamily::WindowListSettings,
        ));
        let indicators = ChildNodes::default()
            .quiet(
                &state,
                WindowListIndicatorKey::RowLayout,
                SettingSwitch::<WindowListSettingsGroup>::new(
                    WindowListIndicatorKey::RowLayout.title(),
                    |_position| Phosphor::Folders(Weight::Regular),
                    SwitchPresses {
                        turning_on: "enclose neighbouring windows from one directory under one \
                                     heading",
                        turning_off: "show every window on its own with its directory",
                    },
                    |input| SwitchReading::from(SwitchPosition::from(input.row_layout)),
                ),
            )
            .quiet(
                &state,
                WindowListIndicatorKey::TitleLength,
                SettingSwitch::<WindowListSettingsGroup>::new(
                    WindowListIndicatorKey::TitleLength.title(),
                    |_position| Phosphor::Scissors(Weight::Regular),
                    SwitchPresses {
                        turning_on: "cut long window titles off at the configured width",
                        turning_off: "show every window title in full",
                    },
                    |input| SwitchReading::from(SwitchPosition::from(input.title_length)),
                ),
            );
        Self { indicators, state }
    }
}

impl From<KeyedChildEvent<WindowListIndicatorKey, SettingMessage>> for WindowListSettingsMessage {
    fn from(event: KeyedChildEvent<WindowListIndicatorKey, SettingMessage>) -> Self {
        WindowListSettingsMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for WindowListSettingsMessage {
    fn from(message: NodeStateMessage) -> Self {
        WindowListSettingsMessage::State(message)
    }
}

impl Index<WindowListIndicatorKey> for WindowListSettingsGroup {
    type Output = dyn IndicatorNode<WindowListSettingsGroup>;

    fn index(&self, key: WindowListIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for WindowListSettingsGroup {
    type ChildKey = WindowListIndicatorKey;
    type Child = dyn IndicatorNode<WindowListSettingsGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = &'parent WindowList;
    type Message = WindowListSettingsMessage;

    fn child_keys(&self) -> impl Iterator<Item = WindowListIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for WindowListSettingsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::WindowListSettings.title())
    }
}

impl WindowListSettingsGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        window_list: &'node WindowList,
    ) -> Vec<MenuItem<'node, WindowListSettingsMessage>> {
        self.indicators
            .menu_rows(window_list, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        window_list: &'node WindowList,
    ) -> Element<'node, WindowListSettingsMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::Folders(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            window_list,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        clock: Clock,
        window_list: &WindowList,
    ) -> CardOffer {
        self.indicators.named_card(row, window_list, config, clock)
    }

    pub fn update(
        &mut self,
        message: WindowListSettingsMessage,
    ) -> NodeAction<WindowListSettingsMessage> {
        match message {
            WindowListSettingsMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(SettingMessage::Pressed) => {
                    NodeAction::Shell(ShellRequest::WindowPreference(match key {
                        WindowListIndicatorKey::RowLayout => {
                            WindowPreferenceMessage::ToggleRowLayout
                        }
                        WindowListIndicatorKey::TitleLength => {
                            WindowPreferenceMessage::ToggleTitleLength
                        }
                    }))
                }
                ChildEvent::Node(SettingMessage::ResetToTheme | SettingMessage::Controlled(_)) => {
                    NodeAction::None
                }
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            WindowListSettingsMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
