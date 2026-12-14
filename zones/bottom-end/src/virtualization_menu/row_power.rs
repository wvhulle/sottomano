use std::{borrow::Cow, future::Future};

use corredo::press_actions::MouseGesture;
use iced::{Alignment, Element, Task, widget::row};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{GestureResponse, NodeGesture, NodeGestures, PowerGlyph},
    toggle_control::SwitchPosition,
    unit_switch::UnitSwitch,
};
use sottomano_system_commands::sink_write_errors::GuestPowerError;
use sottomano_toml_config::Config;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowPower<PowerRequest> {
    SwitchedOn(PowerRequest),
    SwitchedOff(PowerRequest),
    Stoppable(PowerRequest),
    Unpowered,
}

#[derive(Debug, Clone, Copy)]
pub struct PowerHints {
    pub stopping: &'static str,
    pub starting: &'static str,
}

impl<PowerRequest> RowPower<PowerRequest> {
    pub fn gestures<'node, Message: 'node>(
        &self,
        hints: PowerHints,
        pressed: Message,
    ) -> NodeGestures<'node, Message> {
        let gesture = |does: &'static str, response| NodeGesture {
            gesture: MouseGesture::LeftClick,
            does: Cow::Borrowed(does),
            response,
        };
        NodeGestures {
            gestures: match self {
                RowPower::SwitchedOn(_) => vec![gesture(
                    hints.stopping,
                    GestureResponse::Switches {
                        position: SwitchPosition::On,
                        message: pressed,
                    },
                )],
                RowPower::SwitchedOff(_) => vec![gesture(
                    hints.starting,
                    GestureResponse::Switches {
                        position: SwitchPosition::Off,
                        message: pressed,
                    },
                )],
                RowPower::Stoppable(_) => {
                    vec![gesture(hints.stopping, GestureResponse::Stops(pressed))]
                }
                RowPower::Unpowered => Vec::new(),
            },
        }
    }
}

#[must_use]
pub fn power_switched<'node, Message: 'node>(
    config: &Config,
    value: Element<'node, Message>,
    power_glyph: PowerGlyph,
) -> Element<'node, Message> {
    match power_glyph {
        PowerGlyph::Absent => value,
        PowerGlyph::Switch(_) | PowerGlyph::Stop => row![value, power_glyph.view(config)]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
    }
}

pub fn power_change_task<Message: Send + 'static>(
    power_change: impl Future<Output = Result<(), GuestPowerError>> + Send + 'static,
    refused: fn(GuestPowerError) -> Message,
) -> Task<Message> {
    Task::future(async move { power_change.await.err() })
        .and_then(move |refusal| Task::done(refused(refusal)))
}

pub fn unit_switch_gestures<'node, Message: 'node>(
    unit_switch: &UnitSwitch,
    switch_message: Message,
) -> NodeGestures<'node, Message> {
    let Some(activity) = unit_switch.activity() else {
        return NodeGestures::default();
    };
    let position = SwitchPosition::from(activity);
    let presses = unit_switch.face.presses;
    NodeGestures {
        gestures: vec![NodeGesture {
            gesture: MouseGesture::LeftClick,
            does: Cow::Borrowed(match position {
                SwitchPosition::On => presses.turning_off,
                SwitchPosition::Off => presses.turning_on,
            }),
            response: GestureResponse::Switches {
                position,
                message: switch_message,
            },
        }],
    }
}
