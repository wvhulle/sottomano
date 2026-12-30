use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
            IndicatorNode, KeyedChildEvent, KeyedGroupMessage, NodeAction, NodeGestures,
            NodeStateMessage, group_state_changed, indicator_state_changed, panel_node::PanelNode,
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
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::window_list_setting_indicators::WindowListIndicatorKey,
    menu_handles::menu_group_keys::SettingsGroupKey,
    window_list::{window_preferences::WindowPreferenceMessage, workspace_window_rows::WindowList},
};
use sottomano_toml_config::Config;

use crate::settings_menu::{SettingsInput, SettingsMenu, menu_routing::SettingsMenuMessage};

#[derive(Debug, Clone)]
pub enum WindowListSettingsMessage {
    Indicator(KeyedChildEvent<WindowListIndicatorKey, SettingMessage>),
    State(NodeStateMessage),
}

pub struct WindowListSettingsGroup {
    pub indicators:
        BTreeMap<WindowListIndicatorKey, Box<dyn IndicatorNode<WindowListSettingsGroup>>>,
    pub state: GroupState,
}

impl Default for WindowListSettingsGroup {
    fn default() -> Self {
        let state = GroupState::default();
        let indicators = {
            let indicators: [(
                WindowListIndicatorKey,
                Box<dyn IndicatorNode<WindowListSettingsGroup>>,
            ); 3] = [
                (
                    WindowListIndicatorKey::RowLayout,
                    Box::new(SettingSwitch::<WindowListSettingsGroup>::new(
                        WindowListIndicatorKey::RowLayout.title(),
                        |_position| Phosphor::Folders(Weight::Regular),
                        SwitchPresses {
                            turning_on: "enclose neighbouring windows from one directory under \
                                         one heading",
                            turning_off: "show every window on its own with its directory",
                        },
                        |input| SwitchReading::from(SwitchPosition::from(input.row_layout)),
                    )),
                ),
                (
                    WindowListIndicatorKey::TitleLength,
                    Box::new(SettingSwitch::<WindowListSettingsGroup>::new(
                        WindowListIndicatorKey::TitleLength.title(),
                        |_position| Phosphor::Scissors(Weight::Regular),
                        SwitchPresses {
                            turning_on: "cut long window titles off at the configured width",
                            turning_off: "show every window title in full",
                        },
                        |input| SwitchReading::from(SwitchPosition::from(input.title_length)),
                    )),
                ),
                (
                    WindowListIndicatorKey::DownloadLine,
                    Box::new(SettingSwitch::<WindowListSettingsGroup>::new(
                        WindowListIndicatorKey::DownloadLine.title(),
                        |_position| Phosphor::DownloadSimple(Weight::Regular),
                        SwitchPresses {
                            turning_on: "draw the progress of a Firefox download under its window",
                            turning_off: "leave download progress to the toast on the window",
                        },
                        |input| SwitchReading::from(SwitchPosition::from(input.download_line)),
                    )),
                ),
            ];
            BTreeMap::from(indicators)
        };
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for WindowListSettingsGroup {
    type ChildKey = WindowListIndicatorKey;
    type Child = dyn IndicatorNode<WindowListSettingsGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = &'parent WindowList;
    type Message = WindowListSettingsMessage;

    fn child_keys(&self) -> impl Iterator<Item = WindowListIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for WindowListSettingsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::WindowListSettings.title())
    }
}

impl GroupNode for WindowListSettingsGroup {
    type Parent = SettingsMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: SettingsInput<'node>) -> &'node WindowList {
        input.parent_state.window_list
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Folders(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        _input: SettingsInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &SettingsGroupKey,
        message: WindowListSettingsMessage,
        _input: SettingsInput<'_>,
        _config: &Config,
        _clock: Clock,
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
                        WindowListIndicatorKey::DownloadLine => {
                            WindowPreferenceMessage::ToggleDownloadLine
                        }
                    }))
                }
                ChildEvent::Node(SettingMessage::ResetToTheme | SettingMessage::Controlled(_)) => {
                    NodeAction::None
                }
                ChildEvent::State(message) => indicator_state_changed(
                    &mut self.indicators,
                    key,
                    message,
                    group_key,
                    &self.state,
                ),
            },
            WindowListSettingsMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: SettingsInput<'_>,
        _config: &Config,
    ) -> Subscription<WindowListSettingsMessage> {
        Subscription::none()
    }
}

impl From<KeyedGroupMessage<SettingsGroupKey, WindowListSettingsMessage>> for SettingsMenuMessage {
    fn from(keyed: KeyedGroupMessage<SettingsGroupKey, WindowListSettingsMessage>) -> Self {
        SettingsMenuMessage::WindowListSettings(keyed.message)
    }
}

impl TryFrom<SettingsMenuMessage> for WindowListSettingsMessage {
    type Error = SettingsMenuMessage;

    fn try_from(message: SettingsMenuMessage) -> Result<Self, SettingsMenuMessage> {
        match message {
            SettingsMenuMessage::WindowListSettings(message) => Ok(message),
            other => Err(other),
        }
    }
}
