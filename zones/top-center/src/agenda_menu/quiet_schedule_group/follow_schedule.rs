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

use super::{QuietIndicatorMessage, QuietScheduleGroup, QuietScheduleInput};

pub struct FollowSchedule {
    pub state: ChildState,
    pub sections: BTreeMap<FollowScheduleSection, SectionNode<FollowSchedule>>,
    pub press_states: PressStates<FollowSchedule, SwitchPosition>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FollowScheduleSection {}

impl Default for FollowSchedule {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([]),
            press_states: PressStates::<FollowSchedule, SwitchPosition>::switched(
                |_node, input| PressOffer::Offered(SwitchPosition::from(input.schedule_adherence)),
                SwitchPressTexts {
                    turns_on: "start and end do not disturb on the daily schedule",
                    turns_off: "stop following the daily quiet schedule",
                },
                |_node, position, _input, _config| GestureResponse::Switches {
                    position,
                    message: QuietIndicatorMessage::FollowSchedulePressed,
                },
            ),
        }
    }
}

impl Display for FollowSchedule {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Follow schedule")
    }
}

impl Index<FollowScheduleSection> for FollowSchedule {
    type Output = SectionNode<FollowSchedule>;

    fn index(&self, section: FollowScheduleSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for FollowSchedule {
    type ChildKey = FollowScheduleSection;
    type Child = SectionNode<FollowSchedule>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = QuietScheduleInput<'parent>;
    type Message = QuietIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = FollowScheduleSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<QuietScheduleGroup> for FollowSchedule {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Repeat(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: QuietScheduleInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, QuietIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            StatusLook::from(SwitchPosition::from(input.schedule_adherence)),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: QuietScheduleInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, QuietIndicatorMessage> {
        ControlledValue::Uncontrolled(
            PowerGlyph::Switch(SwitchPosition::from(input.schedule_adherence)).view(config),
        )
    }

    fn gestures<'node>(
        &'node self,
        input: QuietScheduleInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, QuietIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
