use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::NestedMenuLayout, theming::text_color};
use iced::Subscription;
use sottomano_panel_nodes::{
    group_indicators::{
        indicator_controls::IndicatorPinning,
        node_tree::{
            ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
            IndicatorNode, KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures,
            NodeStateMessage, Presence, group_state_changed, indicator_state_changed,
            panel_node::PanelNode,
        },
        toggle_control::{SwitchPosition, SwitchPresses},
    },
    group_menus::group_menu_presentation::MenuBehaviour,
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
    indicator_keys::menu_behaviour_indicators::MenuBehaviourIndicatorKey,
    menu_handles::menu_group_keys::SettingsGroupKey,
};
use sottomano_toml_config::Config;

use crate::settings_menu::{SettingsInput, SettingsMenu, menu_routing::SettingsMenuMessage};

#[derive(Debug, Clone)]
pub enum MenuBehaviourMessage {
    Indicator(KeyedChildEvent<MenuBehaviourIndicatorKey, SettingMessage>),
    State(NodeStateMessage),
}

pub struct MenuBehaviourGroup {
    pub indicators: BTreeMap<MenuBehaviourIndicatorKey, Box<dyn IndicatorNode<MenuBehaviourGroup>>>,
    pub state: GroupState,
}

impl Default for MenuBehaviourGroup {
    fn default() -> Self {
        let mut indicators = {
            let indicators: [(
                MenuBehaviourIndicatorKey,
                Box<dyn IndicatorNode<MenuBehaviourGroup>>,
            ); 5] = [
                (
                    MenuBehaviourIndicatorKey::AccordionMenus,
                    Box::new(SettingSwitch::<MenuBehaviourGroup>::new(
                        MenuBehaviourIndicatorKey::AccordionMenus.title(),
                        |_position| Phosphor::Rows(Weight::Regular),
                        SwitchPresses {
                            turning_on: "open a group's items below its row",
                            turning_off: "open a group's items in a panel beside its row",
                        },
                        |input| {
                            SwitchReading::from(SwitchPosition::from(input.presentation.layout))
                        },
                    )),
                ),
                (
                    MenuBehaviourIndicatorKey::ClickToOpen,
                    Box::new(SettingSwitch::<MenuBehaviourGroup>::new(
                        MenuBehaviourIndicatorKey::ClickToOpen.title(),
                        |_position| Phosphor::CursorClick(Weight::Regular),
                        SwitchPresses {
                            turning_on: "open a menu by clicking its panel icon, until clicked \
                                         away",
                            turning_off: "open a menu by hovering its panel icon, until the \
                                          pointer leaves",
                        },
                        |input| {
                            SwitchReading::from(SwitchPosition::from(
                                input.presentation.open_trigger,
                            ))
                        },
                    )),
                ),
                (
                    MenuBehaviourIndicatorKey::SubmenuConnector,
                    Box::new(SettingSwitch::<MenuBehaviourGroup>::new(
                        MenuBehaviourIndicatorKey::SubmenuConnector.title(),
                        |_position| Phosphor::ChatTeardrop(Weight::Regular),
                        SwitchPresses {
                            turning_on: "join a panel beside a row to that row with a pointed \
                                         connector",
                            turning_off: "set a panel beside a row apart, without a connector",
                        },
                        |input| {
                            SwitchReading::from(SwitchPosition::from(
                                input.presentation.submenu_connector,
                            ))
                        },
                    )),
                ),
                (
                    MenuBehaviourIndicatorKey::ShowEmptyGroups,
                    Box::new(SettingSwitch::<MenuBehaviourGroup>::new(
                        MenuBehaviourIndicatorKey::ShowEmptyGroups.title(),
                        |_position| Phosphor::Empty(Weight::Regular),
                        SwitchPresses {
                            turning_on: "list groups that have nothing in them",
                            turning_off: "leave out groups that have nothing in them",
                        },
                        |input| {
                            SwitchReading::from(SwitchPosition::from(input.empty_group_listing))
                        },
                    )),
                ),
                (
                    MenuBehaviourIndicatorKey::KeepOneGroupOpen,
                    Box::new(
                        SettingSwitch::<MenuBehaviourGroup>::new(
                            MenuBehaviourIndicatorKey::KeepOneGroupOpen.title(),
                            |_position| Phosphor::ListDashes(Weight::Regular),
                            SwitchPresses {
                                turning_on: "close the open group when another opens",
                                turning_off: "keep groups open until pressed again",
                            },
                            |input| {
                                SwitchReading::from(SwitchPosition::from(
                                    input.presentation.accordion_open_limit,
                                ))
                            },
                        )
                        .present_when(|input| {
                            match input.presentation.layout {
                                NestedMenuLayout::Accordion => Presence::Listed,
                                NestedMenuLayout::Cascading => Presence::Unlisted,
                            }
                        }),
                    ),
                ),
            ];
            BTreeMap::from(indicators)
        };
        indicators.values_mut().for_each(|indicator| {
            indicator.state_mut().indicator_mut().pinning = IndicatorPinning::Unpinnable;
        });
        Self {
            indicators,
            state: GroupState::default(),
        }
    }
}

impl From<KeyedChildEvent<MenuBehaviourIndicatorKey, SettingMessage>> for MenuBehaviourMessage {
    fn from(event: KeyedChildEvent<MenuBehaviourIndicatorKey, SettingMessage>) -> Self {
        MenuBehaviourMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for MenuBehaviourMessage {
    fn from(message: NodeStateMessage) -> Self {
        MenuBehaviourMessage::State(message)
    }
}

impl Index<MenuBehaviourIndicatorKey> for MenuBehaviourGroup {
    type Output = dyn IndicatorNode<MenuBehaviourGroup>;

    fn index(&self, key: MenuBehaviourIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for MenuBehaviourGroup {
    type ChildKey = MenuBehaviourIndicatorKey;
    type Child = dyn IndicatorNode<MenuBehaviourGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = MenuBehaviour;
    type Message = MenuBehaviourMessage;

    fn child_keys(&self) -> impl Iterator<Item = MenuBehaviourIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for MenuBehaviourGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::GroupMenuBehaviour.title())
    }
}

impl GroupNode for MenuBehaviourGroup {
    type Parent = SettingsMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: SettingsInput<'node>) -> MenuBehaviour {
        input.parent_state.menu_behaviour
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::CursorClick(Weight::Regular).into()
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
    ) -> Subscription<MenuBehaviourMessage> {
        Subscription::none()
    }

    fn update(
        &mut self,
        group_key: &SettingsGroupKey,
        message: MenuBehaviourMessage,
        _input: SettingsInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<MenuBehaviourMessage> {
        match message {
            MenuBehaviourMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => {
                indicator_state_changed(&mut self.indicators, key, message, group_key, &self.state)
            }
            MenuBehaviourMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
            MenuBehaviourMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::Node(SettingMessage::Pressed),
            }) => NodeAction::Shell(ShellRequest::SwitchMenuBehaviour(key)),
            MenuBehaviourMessage::Indicator(_) => NodeAction::None,
        }
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.state.liveness()
    }
}

impl From<KeyedGroupMessage<SettingsGroupKey, MenuBehaviourMessage>> for SettingsMenuMessage {
    fn from(keyed: KeyedGroupMessage<SettingsGroupKey, MenuBehaviourMessage>) -> Self {
        SettingsMenuMessage::MenuBehaviour(keyed.message)
    }
}

impl TryFrom<SettingsMenuMessage> for MenuBehaviourMessage {
    type Error = SettingsMenuMessage;

    fn try_from(message: SettingsMenuMessage) -> Result<Self, SettingsMenuMessage> {
        match message {
            SettingsMenuMessage::MenuBehaviour(message) => Ok(message),
            other => Err(other),
        }
    }
}
