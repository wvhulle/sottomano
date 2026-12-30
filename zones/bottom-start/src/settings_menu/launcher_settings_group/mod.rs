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
    indicator_keys::launcher_setting_indicators::LauncherIndicatorKey,
    menu_handles::menu_group_keys::SettingsGroupKey,
};
use sottomano_toml_config::Config;

use self::launcher_options::{CategoryAppOrder, LauncherOptions, OpenAppListing};
use crate::settings_menu::{SettingsInput, SettingsMenu, menu_routing::SettingsMenuMessage};

pub mod launcher_options;

#[derive(Debug, Clone)]
pub enum LauncherSettingsMessage {
    HideOpenAppsLoaded(OpenAppListing),
    SortByUsageLoaded(CategoryAppOrder),
    Indicator(KeyedChildEvent<LauncherIndicatorKey, SettingMessage>),
    State(NodeStateMessage),
}

pub struct LauncherSettingsGroup {
    pub indicators: BTreeMap<LauncherIndicatorKey, Box<dyn IndicatorNode<LauncherSettingsGroup>>>,
    pub state: GroupState,
}

impl Default for LauncherSettingsGroup {
    fn default() -> Self {
        let state = GroupState::default();
        let indicators = {
            let indicators: [(
                LauncherIndicatorKey,
                Box<dyn IndicatorNode<LauncherSettingsGroup>>,
            ); 2] = [
                (
                    LauncherIndicatorKey::HideOpenApps,
                    Box::new(SettingSwitch::<LauncherSettingsGroup>::new(
                        LauncherIndicatorKey::HideOpenApps.title(),
                        |_position| Phosphor::EyeSlash(Weight::Regular),
                        SwitchPresses {
                            turning_on: "leave out frequent apps with a window on this workspace",
                            turning_off: "list frequent apps even with a window on this workspace",
                        },
                        |input| SwitchReading::from(SwitchPosition::from(input.open_app_listing)),
                    )),
                ),
                (
                    LauncherIndicatorKey::SortByUsage,
                    Box::new(SettingSwitch::<LauncherSettingsGroup>::new(
                        LauncherIndicatorKey::SortByUsage.title(),
                        |_position| Phosphor::SortAscending(Weight::Regular),
                        SwitchPresses {
                            turning_on: "list the most launched apps first in each category",
                            turning_off: "list the apps in each category alphabetically",
                        },
                        |input| SwitchReading::from(SwitchPosition::from(input.category_app_order)),
                    )),
                ),
            ];
            BTreeMap::from(indicators)
        };
        Self { indicators, state }
    }
}

impl From<KeyedChildEvent<LauncherIndicatorKey, SettingMessage>> for LauncherSettingsMessage {
    fn from(event: KeyedChildEvent<LauncherIndicatorKey, SettingMessage>) -> Self {
        LauncherSettingsMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for LauncherSettingsMessage {
    fn from(message: NodeStateMessage) -> Self {
        LauncherSettingsMessage::State(message)
    }
}

impl Index<LauncherIndicatorKey> for LauncherSettingsGroup {
    type Output = dyn IndicatorNode<LauncherSettingsGroup>;

    fn index(&self, key: LauncherIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for LauncherSettingsGroup {
    type ChildKey = LauncherIndicatorKey;
    type Child = dyn IndicatorNode<LauncherSettingsGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = LauncherOptions;
    type Message = LauncherSettingsMessage;

    fn child_keys(&self) -> impl Iterator<Item = LauncherIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for LauncherSettingsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::LauncherSettings.title())
    }
}

impl GroupNode for LauncherSettingsGroup {
    type Parent = SettingsMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: SettingsInput<'node>) -> LauncherOptions {
        input.parent_state.shell_settings.launcher
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::SquaresFour(Weight::Regular).into()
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

    fn subscription(
        &self,
        _input: SettingsInput<'_>,
        _config: &Config,
    ) -> Subscription<LauncherSettingsMessage> {
        Subscription::none()
    }

    fn update(
        &mut self,
        group_key: &SettingsGroupKey,
        message: LauncherSettingsMessage,
        _input: SettingsInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<LauncherSettingsMessage> {
        match message {
            LauncherSettingsMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => {
                indicator_state_changed(&mut self.indicators, key, message, group_key, &self.state)
            }
            LauncherSettingsMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
            _ => NodeAction::None,
        }
    }
}

impl From<KeyedGroupMessage<SettingsGroupKey, LauncherSettingsMessage>> for SettingsMenuMessage {
    fn from(keyed: KeyedGroupMessage<SettingsGroupKey, LauncherSettingsMessage>) -> Self {
        SettingsMenuMessage::LauncherSettings(keyed.message)
    }
}

impl TryFrom<SettingsMenuMessage> for LauncherSettingsMessage {
    type Error = SettingsMenuMessage;

    fn try_from(message: SettingsMenuMessage) -> Result<Self, SettingsMenuMessage> {
        match message {
            SettingsMenuMessage::LauncherSettings(message) => Ok(message),
            other => Err(other),
        }
    }
}
