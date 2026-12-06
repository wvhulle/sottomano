use iced::{
    Alignment, Element,
    widget::{Row, Space, row},
};
use sottomano_toml_config::Config;

use super::{GroupState, IndicatorState, NodeGestures, NodeStateMessage, PinState};

pub struct PanelItem<'node, Message> {
    members: Vec<Element<'node, Message>>,
    gestures: NodeGestures<'node, Message>,
}

impl<'node, Message: From<NodeStateMessage> + Clone + 'static> PanelItem<'node, Message> {
    #[must_use]
    pub fn new(icon: Element<'node, Message>) -> Self {
        Self {
            members: vec![icon],
            gestures: NodeGestures::default(),
        }
    }

    #[must_use]
    pub fn value(mut self, value: Element<'node, Message>) -> Self {
        self.members.push(value);
        self
    }

    #[must_use]
    pub fn pressed_by(mut self, gestures: NodeGestures<'node, Message>) -> Self {
        self.gestures = gestures;
        self
    }

    #[must_use]
    pub fn view(self, state: &IndicatorState, config: &Config) -> Element<'node, Message> {
        match state.effective_pin() {
            PinState::Pinned => {
                let pressed = self.pressed(config);
                after_item_gap(config, state.panel_item(pressed))
            }
            PinState::Unpinned => Space::new().into(),
        }
    }

    #[must_use]
    pub fn group_view(self, state: &GroupState, config: &Config) -> Element<'node, Message> {
        match state.pin {
            PinState::Pinned => {
                let pressed = self.pressed(config);
                after_item_gap(config, state.panel_item(pressed))
            }
            PinState::Unpinned => Space::new().into(),
        }
    }

    fn pressed(self, config: &Config) -> Element<'node, Message> {
        self.gestures.panel_item(
            Row::with_children(self.members)
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
        )
    }
}

fn after_item_gap<'node, Message: 'node>(
    config: &Config,
    item: Element<'node, Message>,
) -> Element<'node, Message> {
    row![Space::new().width(config.theme.spacing.item_gap), item]
        .align_y(Alignment::Center)
        .into()
}
