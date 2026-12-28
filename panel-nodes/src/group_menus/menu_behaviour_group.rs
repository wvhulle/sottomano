use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout, NestedMenuLayout, NestedMenuPresentation},
    theming::text_color,
};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::menu_behaviour_indicators::MenuBehaviourIndicatorKey,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        indicator_controls::IndicatorPinning,
        node_tree::{
            CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
            IndicatorNode, KeyedChildEvent, NodeGestures, NodeStateMessage, Presence,
            panel_node::PanelNode,
        },
        toggle_control::{SwitchPosition, SwitchPresses},
    },
    group_menus::group_menu_presentation::EmptyGroupListing,
    setting_indicators::{
        SettingMessage,
        setting_switch::{SettingSwitch, SwitchReading},
    },
};

#[derive(Debug, Clone)]
pub enum MenuBehaviourMessage {
    Indicator(KeyedChildEvent<MenuBehaviourIndicatorKey, SettingMessage>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct MenuBehaviour {
    pub presentation: NestedMenuPresentation,
    pub empty_group_listing: EmptyGroupListing,
}

pub struct MenuBehaviourGroup {
    pub indicators: ChildNodes<MenuBehaviourGroup>,
    pub state: GroupState,
}

impl Default for MenuBehaviourGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(
            IndicatorGroupFamily::GroupMenuBehaviour,
        ));
        let mut indicators = ChildNodes::default()
            .quiet(
                &state,
                MenuBehaviourIndicatorKey::AccordionMenus,
                SettingSwitch::<MenuBehaviourGroup>::new(
                    MenuBehaviourIndicatorKey::AccordionMenus.title(),
                    |_position| Phosphor::Rows(Weight::Regular),
                    SwitchPresses {
                        turning_on: "open a group's items below its row",
                        turning_off: "open a group's items in a panel beside its row",
                    },
                    |input| SwitchReading::from(SwitchPosition::from(input.presentation.layout)),
                ),
            )
            .quiet(
                &state,
                MenuBehaviourIndicatorKey::ClickToOpen,
                SettingSwitch::<MenuBehaviourGroup>::new(
                    MenuBehaviourIndicatorKey::ClickToOpen.title(),
                    |_position| Phosphor::CursorClick(Weight::Regular),
                    SwitchPresses {
                        turning_on: "open a menu by clicking its panel icon, until clicked away",
                        turning_off: "open a menu by hovering its panel icon, until the pointer \
                                      leaves",
                    },
                    |input| {
                        SwitchReading::from(SwitchPosition::from(input.presentation.open_trigger))
                    },
                ),
            )
            .quiet(
                &state,
                MenuBehaviourIndicatorKey::SubmenuConnector,
                SettingSwitch::<MenuBehaviourGroup>::new(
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
                ),
            )
            .quiet(
                &state,
                MenuBehaviourIndicatorKey::ShowEmptyGroups,
                SettingSwitch::<MenuBehaviourGroup>::new(
                    MenuBehaviourIndicatorKey::ShowEmptyGroups.title(),
                    |_position| Phosphor::Empty(Weight::Regular),
                    SwitchPresses {
                        turning_on: "list groups that have nothing in them",
                        turning_off: "leave out groups that have nothing in them",
                    },
                    |input| SwitchReading::from(SwitchPosition::from(input.empty_group_listing)),
                ),
            )
            .quiet(
                &state,
                MenuBehaviourIndicatorKey::KeepOneGroupOpen,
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
                .present_when(|input| match input.presentation.layout {
                    NestedMenuLayout::Accordion => Presence::Listed,
                    NestedMenuLayout::Cascading => Presence::Unlisted,
                }),
            );
        indicators.entries.values_mut().for_each(|entry| {
            entry.state_mut().indicator_mut().pinning = IndicatorPinning::Unpinnable;
        });
        Self { indicators, state }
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
        &self.indicators[key]
    }
}

impl PanelNode for MenuBehaviourGroup {
    type ChildKey = MenuBehaviourIndicatorKey;
    type Child = dyn IndicatorNode<MenuBehaviourGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = MenuBehaviour;
    type Message = MenuBehaviourMessage;

    fn child_keys(&self) -> impl Iterator<Item = MenuBehaviourIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for MenuBehaviourGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::GroupMenuBehaviour.title())
    }
}

impl MenuBehaviourGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        behaviour: MenuBehaviour,
    ) -> Vec<MenuItem<'node, MenuBehaviourMessage>> {
        self.indicators
            .menu_rows(behaviour, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        behaviour: MenuBehaviour,
    ) -> Element<'node, MenuBehaviourMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::CursorClick(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            behaviour,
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
        behaviour: MenuBehaviour,
    ) -> CardOffer {
        self.indicators.named_card(row, behaviour, config, clock)
    }
}
