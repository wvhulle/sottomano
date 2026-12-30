use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, ChildEvent, ChildState, GestureResponse, IndicatorNode, Liveness, NodeAction,
        NodeGestures, NodeValue, PowerGlyph, PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::{SwitchPosition, ToggleControl, ToggleMessage, ToggleableSource},
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::Section,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    Source,
    screen_brightness_color::clight_auto_brightness::{
        AutoBrightness, AutoBrightnessSource, BrightnessCalibration,
    },
};
use sottomano_toml_config::Config;

use super::{MonitorGroup, MonitorIndicatorMessage, MonitorInput};

pub struct AutoBrightnessSwitch {
    pub state: ChildState,
    pub toggle: ToggleControl<AutoBrightnessSource>,
    pub sections: BTreeMap<AutoBrightnessSection, SectionNode<AutoBrightnessSwitch>>,
    pub press_states: PressStates<AutoBrightnessSwitch, SwitchPosition>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutoBrightnessSection {
    Switch,
}

impl Default for AutoBrightnessSwitch {
    fn default() -> Self {
        let press_text =
            |calibration| AutoBrightnessSource::press_action_text(&AutoBrightness { calibration });
        Self {
            state: ChildState::default(),
            toggle: ToggleControl::default(),
            sections: BTreeMap::from([(
                AutoBrightnessSection::Switch,
                SectionNode::<AutoBrightnessSwitch>::listed(
                    AutoBrightnessSource::NAME,
                    |node, _input, _config, _clock| Section::from(&node.toggle),
                ),
            )]),
            press_states: PressStates::<AutoBrightnessSwitch, SwitchPosition>::switched(
                |node, _input| match node.toggle.sample.get() {
                    Some(brightness) => {
                        PressOffer::Offered(AutoBrightnessSource::switch_position(brightness))
                    }
                    None => PressOffer::Unoffered,
                },
                SwitchPressTexts {
                    turns_on: press_text(BrightnessCalibration::Fixed),
                    turns_off: press_text(BrightnessCalibration::FromWebcam),
                },
                |_node, position, _input, _config| GestureResponse::Switches {
                    position,
                    message: MonitorIndicatorMessage::AutoBrightnessPressed,
                },
            ),
        }
    }
}

impl Display for AutoBrightnessSwitch {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(AutoBrightnessSource::NAME)
    }
}

impl Index<AutoBrightnessSection> for AutoBrightnessSwitch {
    type Output = SectionNode<AutoBrightnessSwitch>;

    fn index(&self, section: AutoBrightnessSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for AutoBrightnessSwitch {
    type ChildKey = AutoBrightnessSection;
    type Child = SectionNode<AutoBrightnessSwitch>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = MonitorInput<'parent>;
    type Message = MonitorIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = AutoBrightnessSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<MonitorGroup> for AutoBrightnessSwitch {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Eye(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: MonitorInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, MonitorIndicatorMessage> {
        let calibration = self
            .toggle
            .sample
            .get()
            .map(|brightness| brightness.calibration);
        let glyph = match calibration {
            Some(BrightnessCalibration::Fixed) => Phosphor::EyeSlash(Weight::Regular).into(),
            Some(BrightnessCalibration::FromWebcam) | None => self.node_glyph(),
        };
        let look = match calibration {
            Some(BrightnessCalibration::Fixed) => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
            Some(BrightnessCalibration::FromWebcam) | None => StatusLook::default(),
        };
        status_glyph(glyph, look, config.theme.font.icon_size_px)
    }

    fn value<'node>(
        &'node self,
        _input: MonitorInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, MonitorIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&self.toggle.sample).view(
            config,
            |brightness| {
                PowerGlyph::Switch(AutoBrightnessSource::switch_position(brightness)).view(config)
            },
        ))
    }

    fn gestures<'node>(
        &'node self,
        input: MonitorInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, MonitorIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }

    fn update(
        &mut self,
        message: MonitorIndicatorMessage,
        input: MonitorInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<MonitorIndicatorMessage>> {
        let toggled = match message {
            MonitorIndicatorMessage::AutoBrightness(toggle_message) => {
                self.toggle.update(toggle_message, clock)
            }
            MonitorIndicatorMessage::AutoBrightnessPressed => {
                let BusLink::Connected(session_bus) = &input.readings.session_bus else {
                    return NodeAction::None;
                };
                let BusLink::Connected(system_bus) = &input.readings.system_bus else {
                    return NodeAction::None;
                };
                self.toggle.press(&AutoBrightnessSource {
                    session_bus: session_bus.clone(),
                    system_bus: system_bus.clone(),
                })
            }
            MonitorIndicatorMessage::BacklightControlled { .. } => return NodeAction::None,
        };
        toggled
            .map(|toggle_message| {
                ChildEvent::Node(MonitorIndicatorMessage::AutoBrightness(toggle_message))
            })
            .into()
    }

    fn subscription(
        &self,
        input: MonitorInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<MonitorIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => input
                .readings
                .session_bus
                .subscription(|session_bus| {
                    input.readings.system_bus.subscription(|system_bus| {
                        source_subscription(AutoBrightnessSource {
                            session_bus,
                            system_bus,
                        })
                    })
                })
                .map(|delivery| {
                    MonitorIndicatorMessage::AutoBrightness(ToggleMessage::Sample(delivery))
                }),
        }
    }
}
