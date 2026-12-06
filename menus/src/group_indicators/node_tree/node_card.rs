use sottomano_surfaces::hover_cards::{PressAction, hover_card_body::Section};

use super::NodeGestures;

#[derive(Default)]
pub struct NodeCard {
    pub sections: Vec<Section>,
    pub press_actions: Vec<PressAction>,
}

impl NodeCard {
    #[must_use]
    pub fn described<Message: Clone>(
        sections: Vec<Section>,
        gestures: &NodeGestures<'_, Message>,
    ) -> Self {
        Self {
            sections,
            press_actions: gestures.press_actions(),
        }
    }
}

impl From<Vec<Section>> for NodeCard {
    fn from(sections: Vec<Section>) -> Self {
        Self {
            sections,
            press_actions: Vec::new(),
        }
    }
}
