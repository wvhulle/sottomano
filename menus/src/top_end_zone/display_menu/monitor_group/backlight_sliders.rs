use std::{collections::BTreeMap, ops::RangeInclusive};

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::{
    Alignment, Element, Subscription, Task,
    mouse::ScrollDelta,
    widget::{Column, Space, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, hover_card_body::hover_card_source_delivery::AlertWatch},
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
};
use sottomano_system_commands::screen_brightness_color::clightd_backlight_writes;
use sottomano_system_readings::{
    screen_brightness_color::{clightd_backlight, clightd_backlight::Backlight},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use super::backlight::{self, BacklightInput, BacklightMessage, BacklightSlider};
use crate::group_indicators::{
    node_tree::{
        AlertDeclaration, BusLink, GroupSetting, IndicatorState, NodeAction, NodePlace,
        NodeStateMessage, PanelNode, PinState, RestoredStates,
    },
    slider_control::{Action, ControlMessage, SliderControl, as_percent, percent_f},
};

const PERCENT: RangeInclusive<f32> = 0.0..=100.0;
const STEP: f32 = 5.0;

pub struct BacklightSliders {
    pub group: IndicatorGroupIdentity,
    pub sliders: BTreeMap<String, BacklightSlider>,
    pub restored: RestoredStates,
    pub inherited: GroupSetting,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum BacklightSlidersMessage {
    Synced(Vec<Backlight>),
    Reread(Vec<Backlight>),
    Instance(String, BacklightMessage),
    ScrollAll(ScrollDelta),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for BacklightSlidersMessage {
    fn from(message: NodeStateMessage) -> Self {
        BacklightSlidersMessage::State(message)
    }
}

fn instance_message(
    serial: String,
) -> impl Fn(BacklightMessage) -> BacklightSlidersMessage + Clone + Send + 'static {
    move |message| BacklightSlidersMessage::Instance(serial.clone(), message)
}

impl BacklightSliders {
    #[must_use]
    pub fn new(group: IndicatorGroupIdentity) -> Self {
        Self {
            group,
            sliders: BTreeMap::new(),
            restored: RestoredStates::default(),
            inherited: GroupSetting::default(),
            system_bus: BusLink::Disconnected,
        }
    }

    fn synced(
        &mut self,
        known_backlights: Vec<Backlight>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<BacklightSlidersMessage> {
        self.sliders.retain(|serial, _| {
            known_backlights
                .iter()
                .any(|backlight| backlight.serial == *serial)
        });
        let group = &self.group;
        let restored = &self.restored;
        let inherited = &self.inherited;
        NodeAction::Batch(
            known_backlights
                .into_iter()
                .map(|backlight| {
                    let serial = backlight.serial.clone();
                    let backlight_slider =
                        self.sliders.entry(serial.clone()).or_insert_with(|| {
                            let slider = SliderControl::new(
                                format!("Backlight {}", backlight.serial),
                                PERCENT,
                                backlight::face(&backlight),
                            )
                            .scroll_step(STEP)
                            .readout(|value, _| format!("{}%", as_percent(value)))
                            .announces_level("Brightness");
                            let mut row_state = IndicatorState {
                                alerting: AlertDeclaration::Declared,
                                default_watch: AlertWatch::Watched,
                                ..IndicatorState::from(IndicatorKey {
                                    group: group.clone(),
                                    name: (&NodeName::Named(slider.name.clone())).into(),
                                })
                            };
                            restored.prepare(&mut row_state, inherited);
                            BacklightSlider {
                                serial: serial.clone(),
                                slider,
                                state: row_state,
                            }
                        });
                    backlight_slider
                        .slider
                        .update(ControlMessage::Sample(percent_f(backlight.percent)));
                    backlight_slider
                        .level_announced(config, clock)
                        .map(instance_message(serial))
                })
                .collect(),
        )
    }

    fn controlled(
        &mut self,
        serial: String,
        control_message: ControlMessage,
    ) -> NodeAction<BacklightSlidersMessage> {
        let write_settled = matches!(
            control_message,
            ControlMessage::DeviceAccepted {
                write_outcome: Ok(()),
                ..
            }
        );
        let Some(backlight) = self.sliders.get_mut(&serial) else {
            return NodeAction::None;
        };
        match backlight.slider.update(control_message) {
            Action::Opened => {
                self.sliders
                    .iter_mut()
                    .filter(|(other_serial, _)| **other_serial != serial)
                    .for_each(|(_, other)| other.slider.close());
                NodeAction::None
            }
            Action::Commit(value) => ControlMessage::commit(
                "backlight set",
                value,
                clightd_backlight_writes::set(serial.clone(), as_percent(value)),
            )
            .map(move |control| {
                BacklightSlidersMessage::Instance(
                    serial.clone(),
                    BacklightMessage::Control(control),
                )
            })
            .into(),
            Action::None | Action::Right | Action::Adjust(_) if write_settled => {
                match &self.system_bus {
                    BusLink::Connected(system_bus) => Task::perform(
                        clightd_backlight::poll_all(system_bus.clone()),
                        BacklightSlidersMessage::Reread,
                    )
                    .into(),
                    BusLink::Disconnected => NodeAction::None,
                }
            }
            Action::None | Action::Right | Action::Adjust(_) => NodeAction::None,
        }
    }
}

impl BacklightSliders {
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: BacklightInput<'node>,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, BacklightSlidersMessage>> {
        self.sliders
            .iter()
            .map(|(serial, backlight)| {
                backlight.state.menu_item(
                    backlight
                        .view(
                            config,
                            clock,
                            BacklightInput {
                                place: NodePlace::MenuRow(layout),
                                ..input
                            },
                        )
                        .map(instance_message(serial.clone())),
                )
            })
            .collect()
    }
}

impl PanelNode for BacklightSliders {
    type Message = BacklightSlidersMessage;
    type Input<'input> = BacklightInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: BacklightInput<'node>,
    ) -> Element<'node, BacklightSlidersMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => {
                Column::with_children(self.sliders.iter().map(|(serial, backlight)| {
                    backlight
                        .view(
                            config,
                            clock,
                            BacklightInput {
                                place: NodePlace::MenuRow(layout),
                                ..input
                            },
                        )
                        .map(instance_message(serial.clone()))
                }))
                .into()
            }
            NodePlace::PanelItem => row(self
                .sliders
                .iter()
                .filter(|(_, backlight)| backlight.state.effective_pin() == PinState::Pinned)
                .map(|(serial, backlight)| {
                    backlight
                        .view(
                            config,
                            clock,
                            BacklightInput {
                                place: NodePlace::PanelItem,
                                ..input
                            },
                        )
                        .map(instance_message(serial.clone()))
                }))
            .align_y(Alignment::Center)
            .into(),
            NodePlace::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: BacklightSlidersMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<BacklightSlidersMessage> {
        match message {
            BacklightSlidersMessage::Synced(known_backlights)
            | BacklightSlidersMessage::Reread(known_backlights) => {
                self.synced(known_backlights, config, clock)
            }
            BacklightSlidersMessage::Instance(serial, BacklightMessage::Control(control)) => {
                self.controlled(serial, control)
            }
            BacklightSlidersMessage::Instance(serial, message) => {
                let Some(backlight) = self.sliders.get_mut(&serial) else {
                    return NodeAction::None;
                };
                backlight
                    .update(message, config, clock)
                    .map(instance_message(serial))
            }
            BacklightSlidersMessage::ScrollAll(delta) => {
                let serials: Vec<String> = self.sliders.keys().cloned().collect();
                NodeAction::Batch(
                    serials
                        .into_iter()
                        .map(|serial| self.controlled(serial, ControlMessage::Scroll(delta)))
                        .collect(),
                )
            }
            BacklightSlidersMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.restored.update(&message);
                if let NodeStateMessage::Inherit(setting) = &message {
                    self.inherited = setting.clone();
                }
                NodeAction::Batch(
                    self.sliders
                        .iter_mut()
                        .map(|(serial, backlight)| {
                            backlight
                                .update(BacklightMessage::State(message.clone()), config, clock)
                                .map(instance_message(serial.clone()))
                        })
                        .collect(),
                )
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<BacklightSlidersMessage> {
        Subscription::batch(self.sliders.iter().map(|(serial, backlight)| {
            backlight
                .subscription(config)
                .with(serial.clone())
                .map(|(serial, message)| BacklightSlidersMessage::Instance(serial, message))
        }))
    }
}
