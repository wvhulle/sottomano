use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        GestureResponse, IndexedIndicator, IndicatorNode, IndicatorState, PowerGlyph, PressStates,
        SectionNode,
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

use super::{NotificationGroup, NotificationIndicatorMessage, NotificationInput};
use crate::agenda_menu::quiet_schedule_group::quiet_schedule_rows::NEXT_CHANGE_TITLE;

pub struct DoNotDisturb;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DoNotDisturbSection {
    NextChange,
}

pub fn do_not_disturb_indicator()
-> IndexedIndicator<DoNotDisturb, DoNotDisturbSection, SwitchPosition> {
    IndexedIndicator {
        node: DoNotDisturb,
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
            |_node, input| PressOffer::Offered(SwitchPosition::from(input.status.quiet_phase)),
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

impl Display for DoNotDisturb {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Do not disturb")
    }
}

impl IndicatorNode for DoNotDisturb {
    type Group = NotificationGroup;

    fn icon<'node>(
        &'node self,
        input: NotificationInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, NotificationIndicatorMessage> {
        status_glyph(
            Phosphor::Prohibit(Weight::Regular).into(),
            StatusLook::from(input.status.quiet_phase),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: NotificationInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, NotificationIndicatorMessage> {
        ControlledValue::Uncontrolled(
            PowerGlyph::Switch(SwitchPosition::from(input.status.quiet_phase)).view(config),
        )
    }
}
