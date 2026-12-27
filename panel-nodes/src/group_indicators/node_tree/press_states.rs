use std::{borrow::Cow, collections::BTreeMap};

use corredo::press_actions::{MouseGesture, PressAction};
use sottomano_system_readings::systemd_units_journal::unit_active_state::UnitActivity;
use sottomano_toml_config::Config;

use super::{GestureResponse, NodeGesture, NodeGestures, panel_node::PanelNode};
use crate::group_indicators::toggle_control::{SwitchPosition, SwitchPresses};

pub enum PressOffer<State> {
    Offered(State),
    Unoffered,
}

pub type PressResponse<Node, State> =
    for<'node> fn(
        &'node Node,
        State,
        <Node as PanelNode>::ChildInput<'node>,
        &'node Config,
    ) -> GestureResponse<'node, <Node as PanelNode>::Message>;

pub struct PressNode<Node: PanelNode, State> {
    pub gesture: MouseGesture,
    pub does: &'static str,
    pub respond: PressResponse<Node, State>,
}

pub struct PressStates<Node: PanelNode, State> {
    pub current:
        for<'node> fn(&'node Node, <Node as PanelNode>::ChildInput<'node>) -> PressOffer<State>,
    pub presses: BTreeMap<State, Vec<PressNode<Node, State>>>,
}

impl<Node: PanelNode> Default for PressStates<Node, ()> {
    fn default() -> Self {
        Self {
            current: |_node, _input| PressOffer::Unoffered,
            presses: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Copy)]
pub struct SwitchPressTexts {
    pub turns_on: &'static str,
    pub turns_off: &'static str,
}

impl<Node: PanelNode> PressStates<Node, SwitchPosition> {
    #[must_use]
    pub fn switched(
        current: for<'node> fn(
            &'node Node,
            <Node as PanelNode>::ChildInput<'node>,
        ) -> PressOffer<SwitchPosition>,
        texts: SwitchPressTexts,
        respond: PressResponse<Node, SwitchPosition>,
    ) -> Self {
        let press = |does| {
            vec![PressNode {
                gesture: MouseGesture::LeftClick,
                does,
                respond,
            }]
        };
        Self {
            current,
            presses: BTreeMap::from([
                (SwitchPosition::Off, press(texts.turns_on)),
                (SwitchPosition::On, press(texts.turns_off)),
            ]),
        }
    }
}

impl<Node: PanelNode> PressStates<Node, UnitActivity> {
    #[must_use]
    pub fn unit_switched(
        current: for<'node> fn(
            &'node Node,
            <Node as PanelNode>::ChildInput<'node>,
        ) -> PressOffer<UnitActivity>,
        texts: SwitchPresses,
        respond: PressResponse<Node, UnitActivity>,
    ) -> Self {
        Self {
            current,
            presses: [
                UnitActivity::Stopped,
                UnitActivity::Stopping,
                UnitActivity::Starting,
                UnitActivity::Running,
            ]
            .into_iter()
            .map(|activity| {
                let does = match SwitchPosition::from(activity) {
                    SwitchPosition::On => texts.turning_off,
                    SwitchPosition::Off => texts.turning_on,
                };
                let press = PressNode {
                    gesture: MouseGesture::LeftClick,
                    does,
                    respond,
                };
                (activity, vec![press])
            })
            .collect(),
        }
    }
}

impl<Node: PanelNode, State: Copy + Ord> PressStates<Node, State> {
    pub fn offered<'node>(
        &self,
        node: &'node Node,
        input: <Node as PanelNode>::ChildInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, <Node as PanelNode>::Message> {
        match (self.current)(node, input) {
            PressOffer::Unoffered => NodeGestures::default(),
            PressOffer::Offered(state) => NodeGestures {
                gestures: self.presses[&state]
                    .iter()
                    .map(|press| NodeGesture {
                        gesture: press.gesture,
                        does: Cow::Borrowed(press.does),
                        response: (press.respond)(node, state, input, config),
                    })
                    .collect(),
            },
        }
    }

    #[must_use]
    pub fn press_actions(&self) -> Vec<PressAction> {
        self.presses
            .values()
            .flatten()
            .map(|press| PressAction {
                gesture: press.gesture,
                does: Cow::Borrowed(press.does),
            })
            .collect()
    }
}
