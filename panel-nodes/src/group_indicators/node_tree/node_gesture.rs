use std::{borrow::Cow, rc::Rc};

use corredo::{
    popovers::MenuRow,
    press_actions::{Gesture, MouseGesture, PressAction},
    theming::secondary_text_color,
    value_controls::SwitchResponse,
};
use iced::{
    Element,
    mouse::{Interaction, ScrollDelta},
    widget::{Space, mouse_area},
};
use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{Section, shown_hover_card::HoverCard},
};
use sottomano_toml_config::Config;

use crate::group_indicators::{
    indicator_controls::indicator_toggle_switch, indicator_gestures::panel_element_pressed_by,
    toggle_control::SwitchPosition,
};

pub enum GestureResponse<'node, Message> {
    Sends(Message),
    Switches {
        position: SwitchPosition,
        message: Message,
    },
    Settling {
        position: SwitchPosition,
        message: Message,
    },
    Stops(Message),
    Scrolls(Rc<dyn Fn(ScrollDelta) -> Message + 'node>),
}

impl<'node, Message: 'node> GestureResponse<'node, Message> {
    fn map<Lifted: 'node>(
        self,
        lift: impl Fn(Message) -> Lifted + 'node,
    ) -> GestureResponse<'node, Lifted> {
        match self {
            GestureResponse::Sends(message) => GestureResponse::Sends(lift(message)),
            GestureResponse::Switches { position, message } => GestureResponse::Switches {
                position,
                message: lift(message),
            },
            GestureResponse::Settling { position, message } => GestureResponse::Settling {
                position,
                message: lift(message),
            },
            GestureResponse::Stops(message) => GestureResponse::Stops(lift(message)),
            GestureResponse::Scrolls(on_scroll) => {
                GestureResponse::Scrolls(Rc::new(move |delta| lift(on_scroll(delta))))
            }
        }
    }
}

pub struct NodeGesture<'node, Message> {
    pub gesture: MouseGesture,
    pub does: Cow<'static, str>,
    pub response: GestureResponse<'node, Message>,
}

#[derive(Debug, Clone, Copy)]
pub enum PowerGlyph {
    Switch(SwitchPosition),
    Stop,
    Absent,
}

impl PowerGlyph {
    pub fn view<'node, Message: 'node>(self, config: &Config) -> Element<'node, Message> {
        match self {
            PowerGlyph::Switch(position) => {
                indicator_toggle_switch(config, position, SwitchResponse::Pressable)
            }
            PowerGlyph::Stop => IconGlyph::from(Phosphor::Stop(Weight::Fill))
                .view(config.theme.font.icon_size_px, secondary_text_color),
            PowerGlyph::Absent => Space::new().into(),
        }
    }
}

pub struct NodeGestures<'node, Message> {
    pub gestures: Vec<NodeGesture<'node, Message>>,
}

impl<Message> Default for NodeGestures<'_, Message> {
    fn default() -> Self {
        Self {
            gestures: Vec::new(),
        }
    }
}

impl<'node, Message: 'node> NodeGestures<'node, Message> {
    #[must_use]
    pub fn map<Lifted: 'node>(
        self,
        lift: impl Fn(Message) -> Lifted + Clone + 'node,
    ) -> NodeGestures<'node, Lifted> {
        NodeGestures {
            gestures: self
                .gestures
                .into_iter()
                .map(|node_gesture| NodeGesture {
                    gesture: node_gesture.gesture,
                    does: node_gesture.does,
                    response: node_gesture.response.map(lift.clone()),
                })
                .collect(),
        }
    }
}

impl<'node, Message: Clone + 'node> NodeGestures<'node, Message> {
    fn presses(&self) -> Vec<Gesture<Message>> {
        self.gestures
            .iter()
            .filter_map(|node_gesture| match &node_gesture.response {
                GestureResponse::Sends(message)
                | GestureResponse::Switches { message, .. }
                | GestureResponse::Settling { message, .. }
                | GestureResponse::Stops(message) => Some(Gesture::new(
                    node_gesture.gesture,
                    node_gesture.does.clone(),
                    message.clone(),
                )),
                GestureResponse::Scrolls(_) => None,
            })
            .collect()
    }

    #[must_use]
    pub fn press_actions(&self) -> Vec<PressAction> {
        self.gestures
            .iter()
            .map(|node_gesture| PressAction {
                gesture: node_gesture.gesture,
                does: node_gesture.does.clone(),
            })
            .collect()
    }

    #[must_use]
    pub fn hover_card(&self, sections: impl IntoIterator<Item = Section>) -> HoverCard {
        HoverCard::new(sections, self.press_actions(), Vec::new())
    }

    #[must_use]
    pub fn power_glyph(&self) -> PowerGlyph {
        self.gestures
            .iter()
            .find_map(
                |node_gesture| match (&node_gesture.gesture, &node_gesture.response) {
                    (
                        MouseGesture::LeftClick,
                        GestureResponse::Switches { position, .. }
                        | GestureResponse::Settling { position, .. },
                    ) => Some(PowerGlyph::Switch(*position)),
                    (MouseGesture::LeftClick, GestureResponse::Stops(_)) => Some(PowerGlyph::Stop),
                    _ => None,
                },
            )
            .unwrap_or(PowerGlyph::Absent)
    }

    #[must_use]
    fn scroll_response(&self) -> Option<Rc<dyn Fn(ScrollDelta) -> Message + 'node>> {
        self.gestures
            .iter()
            .find_map(|node_gesture| match &node_gesture.response {
                GestureResponse::Scrolls(on_scroll) => Some(Rc::clone(on_scroll)),
                GestureResponse::Sends(_)
                | GestureResponse::Switches { .. }
                | GestureResponse::Settling { .. }
                | GestureResponse::Stops(_) => None,
            })
    }

    #[must_use]
    pub fn cursor(&self) -> Interaction {
        let left_click = self
            .gestures
            .iter()
            .find(|node_gesture| node_gesture.gesture == MouseGesture::LeftClick);
        if let Some(node_gesture) = left_click {
            return match node_gesture.response {
                GestureResponse::Settling { .. } => Interaction::Progress,
                GestureResponse::Sends(_)
                | GestureResponse::Switches { .. }
                | GestureResponse::Stops(_)
                | GestureResponse::Scrolls(_) => Interaction::Pointer,
            };
        }
        if self
            .gestures
            .iter()
            .any(|node_gesture| node_gesture.gesture == MouseGesture::RightClick)
        {
            Interaction::ContextMenu
        } else {
            Interaction::None
        }
    }

    #[must_use]
    pub fn menu_row(&self, row: MenuRow<'node, Message>) -> MenuRow<'node, Message> {
        let pressed = row.pressed_by(&self.presses()).cursor(self.cursor());
        match self.scroll_response() {
            Some(on_scroll) => pressed.on_scroll(move |delta| on_scroll(delta)),
            None => pressed,
        }
    }

    #[must_use]
    pub fn panel_item(&self, element: Element<'node, Message>) -> Element<'node, Message> {
        let pressed = panel_element_pressed_by(element, &self.presses(), self.cursor());
        match self.scroll_response() {
            Some(on_scroll) => mouse_area(pressed)
                .on_scroll(move |delta| on_scroll(delta))
                .into(),
            None => pressed,
        }
    }
}
