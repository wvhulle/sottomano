use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        GestureResponse, IndexedIndicator, IndicatorNode, IndicatorState, PowerGlyph, PressStates,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_toml_config::Config;

use super::{QuietIndicatorMessage, QuietScheduleGroup, QuietScheduleInput};

pub struct FollowSchedule;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FollowScheduleSection {}

pub fn follow_schedule_indicator()
-> IndexedIndicator<FollowSchedule, FollowScheduleSection, SwitchPosition> {
    IndexedIndicator {
        node: FollowSchedule,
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

impl Display for FollowSchedule {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Follow schedule")
    }
}

impl IndicatorNode for FollowSchedule {
    type Group = QuietScheduleGroup;

    fn icon<'node>(
        &'node self,
        input: QuietScheduleInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, QuietIndicatorMessage> {
        status_glyph(
            Phosphor::Repeat(Weight::Regular).into(),
            StatusLook::from(SwitchPosition::from(input.schedule_adherence)),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: QuietScheduleInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, QuietIndicatorMessage> {
        ControlledValue::Uncontrolled(
            PowerGlyph::Switch(SwitchPosition::from(input.schedule_adherence)).view(config),
        )
    }
}
