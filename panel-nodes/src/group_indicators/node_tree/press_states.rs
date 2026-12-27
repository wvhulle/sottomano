use std::{borrow::Cow, collections::BTreeMap};

use corredo::press_actions::{MouseGesture, PressAction};
use sottomano_toml_config::Config;

use super::{GestureResponse, NodeGesture, NodeGestures, panel_node::PanelNode};
use crate::group_indicators::toggle_control::SwitchPosition;

pub enum PressOffer<State> {
    Offered(State),
    Unoffered,
}

pub type PressResponse<Node, State, Group> =
    for<'node> fn(
        &'node Node,
        State,
        <Group as PanelNode>::ChildInput<'node>,
        &'node Config,
    ) -> GestureResponse<'node, <Group as PanelNode>::ChildMessage>;

pub struct PressNode<Node, State, Group: PanelNode> {
    pub gesture: MouseGesture,
    pub does: &'static str,
    pub respond: PressResponse<Node, State, Group>,
}

pub struct PressStates<Node, State, Group: PanelNode> {
    pub current: for<'node> fn(&'node Node, Group::ChildInput<'node>) -> PressOffer<State>,
    pub presses: BTreeMap<State, Vec<PressNode<Node, State, Group>>>,
}

impl<Node, Group: PanelNode> Default for PressStates<Node, (), Group> {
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

impl<Node, Group: PanelNode> PressStates<Node, SwitchPosition, Group> {
    #[must_use]
    pub fn switched(
        current: for<'node> fn(&'node Node, Group::ChildInput<'node>) -> PressOffer<SwitchPosition>,
        texts: SwitchPressTexts,
        respond: PressResponse<Node, SwitchPosition, Group>,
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

impl<Node, State: Copy + Ord, Group: PanelNode> PressStates<Node, State, Group> {
    pub fn offered<'node>(
        &self,
        node: &'node Node,
        input: Group::ChildInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, Group::ChildMessage> {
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
