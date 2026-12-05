use sottomano_surfaces::notification_toasts::toast_requests::ToastRequests;
mod group_expansion_state;
mod group_hover_card;
mod group_node;
pub(crate) mod group_panel_view;
mod indicator_listing;

use std::rc::Rc;

use iced::{Subscription, mouse::ScrollDelta};
use sottomano_surfaces::{
    hover_cards::{HoverCardMessage, PanelPinOrigin, PopupMessage},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_toml_config::Config;

pub use self::{
    group_expansion_state::{GroupExpansions, IndicatorGroupExpansionMessage},
    group_node::GroupNode,
    indicator_listing::IndicatorListing,
};
use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{NodeSources, no_sources},
    },
    group_menus::{
        group_menu_state::{
            GroupMenuMessage, GroupMenuPin, GroupMenuTopic, PanelPin, PanelPinDuration,
        },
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

#[derive(Clone)]
enum HandleScrollForwarding<'view> {
    NotForwarded,
    Forwarded {
        scroll_does: &'static str,
        on_scroll: Rc<dyn Fn(ScrollDelta) -> IndicatorGroupInteraction + 'view>,
    },
}

pub(crate) type GroupSources<'view> =
    Rc<dyn Fn(GroupSourceDemand) -> Subscription<PanelMenusMessage> + 'view>;
type RowsBuilder<'view> = Box<dyn Fn() -> IndicatorListing<'view> + 'view>;

pub struct IndicatorGroupContent<'view> {
    pub(crate) group_identity: IndicatorGroupIdentity,
    pub(crate) group_title: IndicatorGroupTitle,
    headline_indicator: GroupIndicator<'view>,
    scroll_forwarding: HandleScrollForwarding<'view>,
    rows: RowsBuilder<'view>,
    panel_pin: PanelPinOrigin,
    sources: GroupSources<'view>,
    own_sources: NodeSources<'view>,
}

impl<'view> IndicatorGroupContent<'view> {
    pub fn expandable(
        family: IndicatorGroupFamily,
        headline_indicator: GroupIndicator<'view>,
        rows: impl Fn() -> IndicatorListing<'view> + 'view,
    ) -> Self {
        Self::expandable_instance(
            IndicatorGroupIdentity::sole(family),
            IndicatorGroupTitle::fixed(family.title()),
            headline_indicator,
            rows,
        )
    }

    pub fn expandable_instance(
        group_identity: IndicatorGroupIdentity,
        group_title: IndicatorGroupTitle,
        headline_indicator: GroupIndicator<'view>,
        rows: impl Fn() -> IndicatorListing<'view> + 'view,
    ) -> Self {
        Self {
            group_identity,
            group_title,
            headline_indicator,
            scroll_forwarding: HandleScrollForwarding::NotForwarded,
            rows: Box::new(rows),
            panel_pin: PanelPinOrigin::Unpinned,
            sources: Rc::new(|_| Subscription::none()),
            own_sources: no_sources(),
        }
    }

    #[must_use]
    pub fn with_demand_sources(
        self,
        sources: impl Fn(GroupSourceDemand) -> Subscription<PanelMenusMessage> + 'view,
    ) -> Self {
        Self {
            sources: Rc::new(sources),
            ..self
        }
    }

    #[must_use]
    pub fn identity(&self) -> &IndicatorGroupIdentity {
        &self.group_identity
    }

    #[must_use]
    pub fn family(&self) -> IndicatorGroupFamily {
        self.group_identity.family
    }

    pub(crate) fn listing(&self) -> IndicatorListing<'view> {
        (self.rows)()
    }

    #[must_use]
    pub fn with_sources(
        self,
        own_sources: impl Fn(&Config) -> Subscription<PanelMenusMessage> + 'view,
    ) -> Self {
        Self {
            own_sources: Rc::new(own_sources),
            ..self
        }
    }

    pub(crate) fn own_sources(&self, config: &Config) -> Subscription<PanelMenusMessage> {
        (self.own_sources)(config)
    }

    pub(crate) fn headline_sources(&self) -> Subscription<PanelMenusMessage> {
        (self.sources)(GroupSourceDemand::showing(GroupSurface::SummaryOnly))
    }

    pub(crate) fn shared_sources(&self) -> GroupSources<'view> {
        Rc::clone(&self.sources)
    }

    pub(crate) fn expand_interaction(&self) -> IndicatorGroupInteraction {
        IndicatorGroupInteraction::expand_group(self.group_identity.clone())
    }

    pub(crate) fn expansion_interaction(
        &self,
        expansion: IndicatorGroupExpansionMessage,
    ) -> IndicatorGroupInteraction {
        IndicatorGroupInteraction::GroupMenus(GroupMenuMessage::Expansion {
            group: self.group_identity.clone(),
            expansion,
        })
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
    pub fn forwards_scroll<Interaction: Into<IndicatorGroupInteraction>>(
        self,
        scroll_does: &'static str,
        on_scroll: impl Fn(ScrollDelta) -> Interaction + 'view,
    ) -> Self {
        Self {
            scroll_forwarding: HandleScrollForwarding::Forwarded {
                scroll_does,
                on_scroll: Rc::new(move |delta| on_scroll(delta).into()),
            },
            ..self
        }
    }
}
