use std::future::Future;

use corredo::{popovers::ControlledValue, press_actions::MouseGesture};
use iced::{Element, Task};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        GestureResponse, PowerGlyph, PressStates,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer, PressResponse},
    },
    toggle_control::SwitchPosition,
};
use sottomano_system_commands::sink_write_errors::GuestPowerError;
use sottomano_toml_config::Config;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuestPower<PowerRequest> {
    SwitchedOn(PowerRequest),
    SwitchedOff(PowerRequest),
    Stoppable(PowerRequest),
    Unpowered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PowerPress {
    SwitchesOff,
    SwitchesOn,
    Stops,
}

#[derive(Debug, Clone, Copy)]
pub struct PowerPressText {
    pub press: PowerPress,
    pub does: &'static str,
}

#[derive(Debug, Clone)]
pub enum GuestPowerMessage {
    Pressed,
    PowerRefused(GuestPowerError),
}

impl<PowerRequest> GuestPower<PowerRequest> {
    pub const fn press_offer(&self) -> PressOffer<PowerPress> {
        match self {
            GuestPower::SwitchedOn(_) => PressOffer::Offered(PowerPress::SwitchesOff),
            GuestPower::SwitchedOff(_) => PressOffer::Offered(PowerPress::SwitchesOn),
            GuestPower::Stoppable(_) => PressOffer::Offered(PowerPress::Stops),
            GuestPower::Unpowered => PressOffer::Unoffered,
        }
    }
}

impl PowerPress {
    pub fn response<'node, Message>(self, pressed: Message) -> GestureResponse<'node, Message> {
        match self {
            PowerPress::SwitchesOff => GestureResponse::Switches {
                position: SwitchPosition::On,
                message: pressed,
            },
            PowerPress::SwitchesOn => GestureResponse::Switches {
                position: SwitchPosition::Off,
                message: pressed,
            },
            PowerPress::Stops => GestureResponse::Stops(pressed),
        }
    }
}

pub fn power_press_states<Node: PanelNode>(
    press_texts: &[PowerPressText],
    current: for<'node> fn(
        &'node Node,
        <Node as PanelNode>::ChildInput<'node>,
    ) -> PressOffer<PowerPress>,
    respond: PressResponse<Node, PowerPress>,
) -> PressStates<Node, PowerPress> {
    PressStates {
        current,
        presses: press_texts
            .iter()
            .map(|PowerPressText { press, does }| {
                let press_node = PressNode {
                    gesture: MouseGesture::LeftClick,
                    does,
                    respond,
                };
                (*press, vec![press_node])
            })
            .collect(),
    }
}

#[must_use]
pub fn power_switched<'node, Message: 'node>(
    config: &Config,
    value: Element<'node, Message>,
    power_glyph: PowerGlyph,
) -> ControlledValue<'node, Message> {
    match power_glyph {
        PowerGlyph::Absent => ControlledValue::Uncontrolled(value),
        PowerGlyph::Switch(_) | PowerGlyph::Stop => ControlledValue::Controlled {
            reading: value,
            control: power_glyph.view(config),
        },
    }
}

pub fn power_change_task<Message: Send + 'static>(
    power_change: impl Future<Output = Result<(), GuestPowerError>> + Send + 'static,
    refused: fn(GuestPowerError) -> Message,
) -> Task<Message> {
    Task::future(async move { power_change.await.err() })
        .and_then(move |refusal| Task::done(refused(refusal)))
}
