use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildState, GestureResponse, IndicatorNode, NodeGestures, PowerGlyph, Presence,
        PressStates, SectionNode,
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
    hover_cards::hover_card_body::Section,
    localized_text::localized_durations::duration_text,
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_text},
};
use sottomano_toml_config::Config;

use super::{
    DarkModeGroup, DarkModeIndicatorMessage, DarkModeInput,
    auto_switch_schedule::{ScheduleStatus, next_switch_body},
};

const NEXT_SWITCH_TITLE: &str = "Next switch";

pub struct AutoSwitch {
    pub state: ChildState,
    pub sections: BTreeMap<AutoSwitchSection, SectionNode<AutoSwitch>>,
    pub press_states: PressStates<AutoSwitch, SwitchPosition>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutoSwitchSection {
    NextSwitch,
}

impl Default for AutoSwitch {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                AutoSwitchSection::NextSwitch,
                SectionNode::<AutoSwitch> {
                    title: NEXT_SWITCH_TITLE,
                    presence: |_node, input| match input
                        .readings
                        .auto_switch
                        .saved_schedule
                        .auto_switch_arming
                        .into()
                    {
                        SwitchPosition::On => Presence::Listed,
                        SwitchPosition::Off => Presence::Unlisted,
                    },
                    draw: |_node, input, config, clock| {
                        Section::shell(
                            NEXT_SWITCH_TITLE,
                            &input.readings.auto_switch,
                            config,
                            clock,
                            next_switch_body,
                        )
                    },
                },
            )]),
            press_states: PressStates::<AutoSwitch, SwitchPosition>::switched(
                |_node, input| {
                    PressOffer::Offered(
                        input
                            .readings
                            .auto_switch
                            .saved_schedule
                            .auto_switch_arming
                            .into(),
                    )
                },
                SwitchPressTexts {
                    turns_on: "switch to light at sunrise and to dark at sunset",
                    turns_off: "stop switching between light and dark at sunrise and sunset",
                },
                |_node, position, _input, _config| GestureResponse::Switches {
                    position,
                    message: DarkModeIndicatorMessage::AutoSwitchPressed,
                },
            ),
        }
    }
}

impl Display for AutoSwitch {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Dark mode auto-switch")
    }
}

impl Index<AutoSwitchSection> for AutoSwitch {
    type Output = SectionNode<AutoSwitch>;

    fn index(&self, section: AutoSwitchSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for AutoSwitch {
    type ChildKey = AutoSwitchSection;
    type Child = SectionNode<AutoSwitch>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = DarkModeInput<'parent>;
    type Message = DarkModeIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = AutoSwitchSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<DarkModeGroup> for AutoSwitch {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: DarkModeInput<'_>, _clock: Clock) -> Presence {
        input.readings.schedule_presence()
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Clock(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: DarkModeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, DarkModeIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            StatusLook::from(input.readings.auto_switch.saved_schedule.auto_switch_arming),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: DarkModeInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, DarkModeIndicatorMessage> {
        let now = clock.utc();
        let schedule = &input.readings.auto_switch;
        let control =
            PowerGlyph::Switch(schedule.saved_schedule.auto_switch_arming.into()).view(config);
        match schedule.status_at(now) {
            ScheduleStatus::Following { upcoming, .. } => ControlledValue::Controlled {
                reading: panel_text(
                    &config.theme.font,
                    duration_text(upcoming.switch_time - now, config.calendar.locale),
                )
                .into(),
                control,
            },
            ScheduleStatus::Disarmed
            | ScheduleStatus::AwaitingLocationFix
            | ScheduleStatus::NoSunEvents => ControlledValue::Controlled {
                reading: Space::new().into(),
                control,
            },
        }
    }

    fn gestures<'node>(
        &'node self,
        input: DarkModeInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, DarkModeIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
