use std::{collections::BTreeMap, ops::RangeInclusive};

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::{
    Alignment, Element, Subscription, Task,
    mouse::ScrollDelta,
    widget::{Column, Space, row},
};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::ToastBell,
    node_tree::{
        BusLink, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelNode, PinState, RestoredStates,
    },
    slider_control::{Action, ControlMessage, SliderControl, as_percent, percent_f},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::AlertWatch},
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
};
use sottomano_system_commands::screen_brightness_color::clightd_backlight_writes;
use sottomano_system_readings::{
    screen_brightness_color::{clightd_backlight, clightd_backlight::Backlight},
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
};
use sottomano_toml_config::{Config, percentage::Percentage};

use super::backlight::{self, BacklightFromParent, BacklightMessage, BacklightSlider};

const PERCENT: RangeInclusive<f32> = 0.0..=100.0;

pub struct BacklightSliders {
    pub group: IndicatorGroupIdentity,
    pub sliders: BTreeMap<String, BacklightSlider>,
    pub restored: RestoredStates,
    pub session_bus: BusLink<SessionBus>,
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
            session_bus: BusLink::Connecting,
            system_bus: BusLink::Connecting,
        }
    }

    fn synced(
        &mut self,
        known_backlights: Vec<Backlight>,
        config: &Config,
        clock: Clock,

        parent_state: &GroupState,
    ) -> NodeAction<BacklightSlidersMessage> {
        self.sliders.retain(|serial, _| {
            known_backlights
                .iter()
                .any(|backlight| backlight.serial == *serial)
        });
        let group = &self.group;
        let restored = &self.restored;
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
                            .readout(|value, _| format!("{}%", as_percent(value)))
                            .announces_level("Brightness");
                            let mut row_state = IndicatorState {
                                bell: ToastBell::Present {
                                    default_watch: AlertWatch::Watched,
                                },
                                ..IndicatorState::from(IndicatorKey {
                                    group: group.clone(),
                                    name: (&NodeName::Named(slider.name.clone())).into(),
                                })
                            };
                            restored.prepare(&mut row_state);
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
                        .level_announced(config, clock, parent_state)
                        .map(instance_message(serial))
                })
                .collect(),
        )
    }

    fn controlled(
        &mut self,
        serial: String,
        control_message: ControlMessage,
        scroll_step: Percentage,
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
        backlight.slider.scroll_by(scroll_step);
        match backlight.slider.update(control_message) {
            Action::Opened => {
                self.sliders
                    .iter_mut()
                    .filter(|(other_serial, _)| **other_serial != serial)
                    .for_each(|(_, other)| other.slider.close());
                NodeAction::None
            }
            Action::Commit(value) => {
                let BusLink::Connected(session_bus) = &self.session_bus else {
                    return NodeAction::None;
                };
                let BusLink::Connected(system_bus) = &self.system_bus else {
                    return NodeAction::None;
                };
                ControlMessage::commit(
                    "backlight set",
                    value,
                    clightd_backlight_writes::set(
                        session_bus.clone(),
                        system_bus.clone(),
                        serial.clone(),
                        as_percent(value),
                    ),
                )
                .map(move |control| {
                    BacklightSlidersMessage::Instance(
                        serial.clone(),
                        BacklightMessage::Control(control),
                    )
                })
                .into()
            }
            Action::None | Action::Right | Action::Adjust(_) if write_settled => {
                match &self.system_bus {
                    BusLink::Connected(system_bus) => Task::perform(
                        clightd_backlight::poll_all(system_bus.clone()),
                        BacklightSlidersMessage::Reread,
                    )
                    .into(),
                    BusLink::Connecting | BusLink::ConnectionLost(_) => NodeAction::None,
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
        input: BacklightFromParent<'node>,
        layout: MenuRowLayout,
        group_state: &'node GroupState,
    ) -> Vec<MenuItem<'node, BacklightSlidersMessage>> {
        self.sliders
            .iter()
            .map(|(serial, backlight)| {
                backlight.state.menu_item(
                    backlight
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            input,
                            group_state,
                        )
                        .map(instance_message(serial.clone())),
                    group_state,
                )
            })
            .collect()
    }
}

impl PanelNode for BacklightSliders {
    type Message = BacklightSlidersMessage;
    type FromParent<'parent> = BacklightFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, BacklightSlidersMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => {
                Column::with_children(self.sliders.iter().map(|(serial, backlight)| {
                    backlight
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            from_parent,
                            parent_state,
                        )
                        .map(instance_message(serial.clone()))
                }))
                .into()
            }
            DrawPlacement::PanelItem => row(self
                .sliders
                .iter()
                .filter(|(_, backlight)| {
                    backlight.state.effective_pin(parent_state) == PinState::Pinned
                })
                .map(|(serial, backlight)| {
                    backlight
                        .view(
                            config,
                            clock,
                            DrawPlacement::PanelItem,
                            from_parent,
                            parent_state,
                        )
                        .map(instance_message(serial.clone()))
                }))
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: BacklightSlidersMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<BacklightSlidersMessage> {
        match message {
            BacklightSlidersMessage::Synced(known_backlights)
            | BacklightSlidersMessage::Reread(known_backlights) => {
                self.synced(known_backlights, config, clock, parent_state)
            }
            BacklightSlidersMessage::Instance(serial, BacklightMessage::Control(control)) => {
                self.controlled(serial, control, config.sliders.scroll_step)
            }
            BacklightSlidersMessage::Instance(serial, message) => {
                let Some(backlight) = self.sliders.get_mut(&serial) else {
                    return NodeAction::None;
                };
                backlight
                    .update(message, config, clock, parent_state)
                    .map(instance_message(serial))
            }
            BacklightSlidersMessage::ScrollAll(delta) => {
                let serials: Vec<String> = self.sliders.keys().cloned().collect();
                NodeAction::Batch(
                    serials
                        .into_iter()
                        .map(|serial| {
                            self.controlled(
                                serial,
                                ControlMessage::Scroll(delta),
                                config.sliders.scroll_step,
                            )
                        })
                        .collect(),
                )
            }
            BacklightSlidersMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.system_bus.adopt(&message);
                self.restored.update(&message);
                NodeAction::Batch(
                    self.sliders
                        .iter_mut()
                        .map(|(serial, backlight)| {
                            backlight
                                .update(
                                    BacklightMessage::State(message.clone()),
                                    config,
                                    clock,
                                    parent_state,
                                )
                                .map(instance_message(serial.clone()))
                        })
                        .collect(),
                )
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<BacklightSlidersMessage> {
        Subscription::batch(self.sliders.iter().map(|(serial, backlight)| {
            backlight
                .subscription(config, parent_state)
                .with(serial.clone())
                .map(|(serial, message)| BacklightSlidersMessage::Instance(serial, message))
        }))
    }
}
