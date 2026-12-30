use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildState, GestureResponse, IndicatorNode, NodeGestures, PowerGlyph, PressStates,
        SectionNode,
        panel_node::PanelNode,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_toml_config::Config;

use super::{NotificationGroup, NotificationIndicatorMessage, NotificationInput};
use crate::agenda_menu::quiet_schedule_group::quiet_schedule_rows::NEXT_CHANGE_TITLE;

pub struct DoNotDisturb {
    pub state: ChildState,
    pub sections: BTreeMap<DoNotDisturbSection, SectionNode<DoNotDisturb>>,
    pub press_states: PressStates<DoNotDisturb, SwitchPosition>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DoNotDisturbSection {
    NextChange,
}

impl Default for DoNotDisturb {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                DoNotDisturbSection::NextChange,
                SectionNode::<DoNotDisturb> {
                    title: NEXT_CHANGE_TITLE,
                    presence: |_node, input| input.quiet_schedule.next_change_presence(input.now),
                    draw: |_node, input, config, clock| {
                        input.quiet_schedule.next_change_section(config, clock)
                    },
                },
            )]),
            press_states: PressStates::<DoNotDisturb, SwitchPosition>::switched(
                |_node, input| {
                    PressOffer::Offered(SwitchPosition::from(input.quiet_schedule.phase))
                },
                SwitchPressTexts {
                    turns_on: "start do not disturb now",
                    turns_off: "end do not disturb now",
                },
                |_node, position, _input, _config| GestureResponse::Switches {
                    position,
                    message: NotificationIndicatorMessage::DoNotDisturbPressed,
                },
            ),
        }
    }
}

impl Display for DoNotDisturb {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Do not disturb")
    }
}

impl Index<DoNotDisturbSection> for DoNotDisturb {
    type Output = SectionNode<DoNotDisturb>;

    fn index(&self, section: DoNotDisturbSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for DoNotDisturb {
    type ChildKey = DoNotDisturbSection;
    type Child = SectionNode<DoNotDisturb>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = NotificationInput<'parent>;
    type Message = NotificationIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = DoNotDisturbSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<NotificationGroup> for DoNotDisturb {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Prohibit(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: NotificationInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, NotificationIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            StatusLook::from(input.quiet_schedule.phase),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: NotificationInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, NotificationIndicatorMessage> {
        ControlledValue::Uncontrolled(
            PowerGlyph::Switch(SwitchPosition::from(input.quiet_schedule.phase)).view(config),
        )
    }

    fn gestures<'node>(
        &'node self,
        input: NotificationInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, NotificationIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
