use sottomano_surfaces::notification_toasts::toast_requests::ToastRequests;
mod group_expansion_state;
mod group_hover_card;
mod group_node;
pub(crate) mod group_panel_view;
mod indicator_listing;

use std::rc::Rc;

use iced::Subscription;
use sottomano_surfaces::{
    hover_cards::{HoverCardMessage, PanelPinOrigin, PopupMessage},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
};

pub use self::{
    group_expansion_state::{
        ExpansionChange, IndicatorGroupExpansion, IndicatorGroupExpansionMessage, KeyedExpansions,
    },
    group_node::GroupNode,
    indicator_listing::IndicatorListing,
};
use crate::{
    group_indicators::{
        group_indicator::GroupIndicator, indicator_group_interaction::IndicatorGroupInteraction,
    },
    group_menus::{
        group_menu_state::{GroupMenuPin, GroupMenuTopic, PanelPin, PanelPinDuration},
        group_source_demand::{GroupSourceDemand, GroupSurface},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HandleScrollForwarding {
    NotForwarded,
    Forwarded(&'static str),
}

pub(crate) type GroupSources<'view> =
    Rc<dyn Fn(GroupSourceDemand) -> Subscription<PanelMenusMessage> + 'view>;
type RowsBuilder<'view> = Box<dyn Fn() -> IndicatorListing<'view> + 'view>;

pub struct IndicatorGroupContent<'view> {
    pub(crate) group_identity: IndicatorGroupIdentity,
    pub(crate) group_title: IndicatorGroupTitle,
    expansion: &'view IndicatorGroupExpansion,
    on_expansion: Rc<dyn Fn(IndicatorGroupExpansionMessage) -> IndicatorGroupInteraction + 'view>,
    headline_indicator: GroupIndicator<'view>,
    scroll_forwarding: HandleScrollForwarding,
    rows: RowsBuilder<'view>,
    panel_pin: PanelPinOrigin,
    sources: GroupSources<'view>,
}

impl<'view> IndicatorGroupContent<'view> {
    pub fn expandable<Interaction: Into<IndicatorGroupInteraction>>(
        family: IndicatorGroupFamily,
        headline_indicator: GroupIndicator<'view>,
        expansion: &'view IndicatorGroupExpansion,
        on_expansion: impl Fn(IndicatorGroupExpansionMessage) -> Interaction + 'view,
        rows: impl Fn() -> IndicatorListing<'view> + 'view,
    ) -> Self {
        Self::expandable_instance(
            IndicatorGroupIdentity::sole(family),
            IndicatorGroupTitle::fixed(family.title()),
            headline_indicator,
            expansion,
            on_expansion,
            rows,
        )
    }

    pub fn expandable_instance<Interaction: Into<IndicatorGroupInteraction>>(
        group_identity: IndicatorGroupIdentity,
        group_title: IndicatorGroupTitle,
        headline_indicator: GroupIndicator<'view>,
        expansion: &'view IndicatorGroupExpansion,
        on_expansion: impl Fn(IndicatorGroupExpansionMessage) -> Interaction + 'view,
        rows: impl Fn() -> IndicatorListing<'view> + 'view,
    ) -> Self {
        Self {
            group_identity,
            group_title,
            expansion,
            on_expansion: Rc::new(move |message| on_expansion(message).into()),
            headline_indicator,
            scroll_forwarding: HandleScrollForwarding::NotForwarded,
            rows: Box::new(rows),
            panel_pin: PanelPinOrigin::Unpinned,
            sources: Rc::new(|_| Subscription::none()),
        }
    }

    #[must_use]
    pub fn with_sources(
        self,
        sources: impl Fn(GroupSourceDemand) -> Subscription<PanelMenusMessage> + 'view,
    ) -> Self {
        Self {
            sources: Rc::new(sources),
            ..self
        }
    }

    #[must_use]
    pub fn family(&self) -> IndicatorGroupFamily {
        self.group_identity.family
    }

    pub(crate) fn listing(&self) -> IndicatorListing<'view> {
        (self.rows)()
    }

    pub(crate) fn headline_sources(&self) -> Subscription<PanelMenusMessage> {
        (self.sources)(GroupSourceDemand::showing(GroupSurface::SummaryOnly))
    }

    pub(crate) fn shared_sources(&self) -> GroupSources<'view> {
        Rc::clone(&self.sources)
    }

    pub(crate) fn expand_interaction(&self) -> IndicatorGroupInteraction {
        (self.on_expansion)(IndicatorGroupExpansionMessage::Expand)
    }

    #[must_use]
    pub fn pinned_from(self, menu: GroupMenuTopic) -> Self {
        Self {
            panel_pin: PanelPinOrigin::Pinned(Box::new(PanelPin {
                menu,
                entry: GroupMenuPin::Group(self.group_identity.clone()),
                duration: PanelPinDuration::Permanent,
            })),
            ..self
        }
    }

    #[must_use]
    pub fn forwards_scroll(self, scroll_does: &'static str) -> Self {
        Self {
            scroll_forwarding: HandleScrollForwarding::Forwarded(scroll_does),
            ..self
        }
    }
}
