use sottomano_surfaces::notification_toasts::toast_requests::ToastRequests;
mod group_expansion_state;

use std::rc::Rc;

use iced::mouse::ScrollDelta;
use sottomano_surfaces::hover_cards::{Gesture, HoverCardMessage, PopupMessage};

pub use self::group_expansion_state::{GroupExpansions, IndicatorGroupExpansionMessage};
use crate::group_indicators::indicator_group_interaction::IndicatorGroupInteraction;

#[derive(Debug, Clone)]
pub enum GroupEvent {
    Interaction(IndicatorGroupInteraction),
    Popup(PopupMessage),
}

impl From<HoverCardMessage> for GroupEvent {
    fn from(hover_card: HoverCardMessage) -> Self {
        GroupEvent::Popup(PopupMessage::HoverCard(hover_card))
    }
}

impl From<PopupMessage> for GroupEvent {
    fn from(popup: PopupMessage) -> Self {
        GroupEvent::Popup(popup)
    }
}

impl<Interaction: Into<IndicatorGroupInteraction>> From<Interaction> for GroupEvent {
    fn from(interaction: Interaction) -> Self {
        GroupEvent::Interaction(interaction.into())
    }
}

pub type GroupToastRequests = ToastRequests<IndicatorGroupInteraction>;

#[derive(Clone)]
pub enum HandleScrollForwarding<'view> {
    NotForwarded,
    Forwarded(Gesture<Rc<dyn Fn(ScrollDelta) -> IndicatorGroupInteraction + 'view>>),
}
