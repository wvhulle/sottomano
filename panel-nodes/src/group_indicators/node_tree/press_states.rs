use std::{borrow::Cow, collections::BTreeMap};

use corredo::press_actions::{MouseGesture, PressAction};
use sottomano_toml_config::Config;

use super::{
    GestureResponse, NodeGesture, NodeGestures,
    indicator_node::{IndicatorNode, ParentInput, ParentMessage},
};
use crate::group_indicators::toggle_control::SwitchPosition;

pub enum PressOffer<State> {
    Offered(State),
    Unoffered,
}

pub type PressResponse<Node, State> = for<'node> fn(
    &'node Node,
    State,
    ParentInput<'node, Node>,
    &'node Config,
) -> GestureResponse<'node, ParentMessage<Node>>;

pub struct PressNode<Node: IndicatorNode, State> {
    pub gesture: MouseGesture,
    pub does: &'static str,
    pub respond: PressResponse<Node, State>,
}

pub struct PressStates<Node: IndicatorNode, State> {
    pub current: for<'node> fn(&'node Node, ParentInput<'node, Node>) -> PressOffer<State>,
    pub presses: BTreeMap<State, Vec<PressNode<Node, State>>>,
}

impl<Node: IndicatorNode> Default for PressStates<Node, ()> {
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

impl<Node: IndicatorNode> PressStates<Node, SwitchPosition> {
    #[must_use]
    pub fn switched(
        current: for<'node> fn(&'node Node, ParentInput<'node, Node>) -> PressOffer<SwitchPosition>,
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

impl<Node: IndicatorNode, State: Copy + Ord> PressStates<Node, State> {
    pub fn offered<'node>(
        &self,
        node: &'node Node,
        input: ParentInput<'node, Node>,
        config: &'node Config,
    ) -> NodeGestures<'node, ParentMessage<Node>> {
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
