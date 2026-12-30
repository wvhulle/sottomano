use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
    rc::Rc,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::{NodeAlert, ToastSource},
    node_tree::{
        ChildEvent, ChildState, GestureResponse, IndicatorNode, Liveness, NodeAction, NodeGestures,
        NodeValue, Presence, PressNode, PressOffer, PressStates, SectionNode,
        panel_node::PanelNode,
    },
    slider_control::{ControlMessage, SliderControl, SliderShownIndicator},
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::latest_source_value::LatestSourceValue,
};
use sottomano_system_readings::{
    Source,
    battery_power_profiles::{
        cpu_tuning_platform_profile::CpuTuningSource,
        power_profiles_daemon::{Profile, ProfileStatusSource},
    },
};
use sottomano_toml_config::Config;

use self::{cpu_tuning_section::cpu_tuning_section, power_profile_control::profile_face};
use super::{PowerGroup, PowerIndicatorMessage, PowerInput};

mod cpu_tuning_section;
pub(super) mod power_profile_control;
mod profile_status_sections;

pub struct PowerProfile {
    pub state: ChildState,
    pub cpu_tuning: LatestSourceValue<CpuTuningSource>,
    pub sections: BTreeMap<PowerProfileSection, SectionNode<PowerProfile>>,
    pub press_states: PressStates<PowerProfile, ()>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PowerProfileSection {
    Status,
    BatteryLife,
    CpuTuning,
}

impl Default for PowerProfile {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            cpu_tuning: LatestSourceValue::default(),
            sections: BTreeMap::from([
                (
                    PowerProfileSection::Status,
                    SectionNode::<PowerProfile>::listed(
                        ProfileStatusSource::NAME,
                        |_node, input, _config, _clock| input.readings.profile.status_section(),
                    ),
                ),
                (
                    PowerProfileSection::BatteryLife,
                    SectionNode::<PowerProfile> {
                        title: "Battery life",
                        presence: battery_life_presence,
                        draw: |_node, input, _config, _clock| {
                            input
                                .readings
                                .profile
                                .battery_life_section(&input.readings.battery)
                        },
                    },
                ),
                (
                    PowerProfileSection::CpuTuning,
                    SectionNode::<PowerProfile>::listed(
                        CpuTuningSource::NAME,
                        |node, _input, _config, _clock| node.cpu_tuning.section(cpu_tuning_section),
                    ),
                ),
            ]),
            press_states: PressStates {
                current: |_node, _input| PressOffer::Offered(()),
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::Scroll,
                        does: "change the value",
                        respond: |_node, (), _input, _config| {
                            GestureResponse::Scrolls(Rc::new(|delta| {
                                PowerIndicatorMessage::ProfileSlider(ControlMessage::Scroll(delta))
                            }))
                        },
                    }],
                )]),
            },
        }
    }
}

fn battery_life_presence(_node: &PowerProfile, input: PowerInput<'_>) -> Presence {
    match input
        .readings
        .profile
        .drain_estimates(&input.readings.battery)
    {
        Some(_) => Presence::Listed,
        None => Presence::Unlisted,
    }
}

fn profile_alert<Message>(control: &SliderControl, config: &Config) -> NodeAlert<Message> {
    NodeAlert::new(
        control.shown_status_look(config),
        ToastSource::Change(control.change_notice(config)),
    )
    .without_recovery_highlight()
}

impl Display for PowerProfile {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Power profile")
    }
}

impl Index<PowerProfileSection> for PowerProfile {
    type Output = SectionNode<PowerProfile>;

    fn index(&self, section: PowerProfileSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for PowerProfile {
    type ChildKey = PowerProfileSection;
    type Child = SectionNode<PowerProfile>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = PowerInput<'parent>;
    type Message = PowerIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = PowerProfileSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<PowerGroup> for PowerProfile {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        profile_face(Profile::Balanced).into()
    }

    fn icon<'node>(
        &'node self,
        input: PowerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, PowerIndicatorMessage> {
        input
            .readings
            .profile
            .control
            .effective_icon()
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: PowerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, PowerIndicatorMessage> {
        let profile = &input.readings.profile;
        ControlledValue::Uncontrolled(NodeValue::from(&profile.status).view(config, |_status| {
            profile
                .control
                .menu_view(config)
                .map(PowerIndicatorMessage::ProfileSlider)
        }))
    }

    fn pinned_view<'node>(
        &'node self,
        input: PowerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, PowerIndicatorMessage> {
        let profile = &input.readings.profile;
        NodeValue::from(&profile.status).view(config, |_status| {
            profile
                .control
                .view(
                    config,
                    SliderShownIndicator {
                        face: profile.control.indicator_face(config),
                        readout: profile.control.indicator_readout(config.calendar.locale),
                    },
                )
                .map(PowerIndicatorMessage::ProfileSlider)
        })
    }

    fn update(
        &mut self,
        message: PowerIndicatorMessage,
        _input: PowerInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<PowerIndicatorMessage>> {
        if let PowerIndicatorMessage::CpuTuning(delivery) = message {
            self.cpu_tuning.receive(delivery, clock);
        }
        NodeAction::None
    }

    fn reading_changed(
        &mut self,
        input: PowerInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<PowerIndicatorMessage>> {
        self.state.raised(
            profile_alert(&input.readings.profile.control, config),
            self.to_string(),
            config,
            clock,
            input.group_state,
        )
    }

    fn subscription(
        &self,
        input: PowerInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<PowerIndicatorMessage> {
        match liveness {
            Liveness::Open => input
                .readings
                .system_bus
                .subscription(|system_bus| source_subscription(CpuTuningSource { system_bus }))
                .map(PowerIndicatorMessage::CpuTuning),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }

    fn gestures<'node>(
        &'node self,
        input: PowerInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, PowerIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
