use sottomano_surfaces::notification_toasts::toast_requests::ToastRequests;
mod group_expansion_state;
mod group_node;
pub(crate) mod group_panel_view;

use std::rc::Rc;

use corredo::transitions::ExpansionState;
use iced::{Subscription, mouse::ScrollDelta};
use sottomano_surfaces::{
    hover_cards::{Gesture, HoverCardMessage, MouseGesture, PopupMessage},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_toml_config::Config;

pub use self::{
    group_expansion_state::{GroupExpansions, IndicatorGroupExpansionMessage},
    group_node::GroupNode,
};
use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{NodeSources, no_sources},
    },
    group_menus::group_menu_state::GroupMenuMessage,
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
    Forwarded(Gesture<Rc<dyn Fn(ScrollDelta) -> IndicatorGroupInteraction + 'view>>),
}

pub struct IndicatorGroupHeader<'view> {
    pub group_identity: IndicatorGroupIdentity,
    pub group_title: IndicatorGroupTitle,
    pub headline_indicator: GroupIndicator<'view>,
    scroll_forwarding: HandleScrollForwarding<'view>,
}

impl<'view> IndicatorGroupHeader<'view> {
    #[must_use]
    pub fn sole(family: IndicatorGroupFamily, headline_indicator: GroupIndicator<'view>) -> Self {
        Self::instance(
            IndicatorGroupIdentity::sole(family),
            IndicatorGroupTitle::fixed(family.title()),
            headline_indicator,
        )
    }

    #[must_use]
    pub fn instance(
        group_identity: IndicatorGroupIdentity,
        group_title: IndicatorGroupTitle,
        headline_indicator: GroupIndicator<'view>,
    ) -> Self {
        Self {
            group_identity,
            group_title,
            headline_indicator,
            scroll_forwarding: HandleScrollForwarding::NotForwarded,
        }
    }

    #[must_use]
    pub fn forwards_scroll<Interaction: Into<IndicatorGroupInteraction>>(
        self,
        scroll_does: &'static str,
        on_scroll: impl Fn(ScrollDelta) -> Interaction + 'view,
    ) -> Self {
        Self {
            scroll_forwarding: HandleScrollForwarding::Forwarded(Gesture::new(
                MouseGesture::Scroll,
                scroll_does,
                Rc::new(move |delta| on_scroll(delta).into()),
            )),
            ..self
        }
    }

    pub(crate) fn handle_toggle_gesture(
        &self,
        expansion_state: ExpansionState,
    ) -> Gesture<IndicatorGroupInteraction> {
        let does = match expansion_state {
            ExpansionState::Expanded => "collapse the group",
            ExpansionState::Collapsed => "expand the group",
        };
        Gesture::new(
            MouseGesture::LeftClick,
            does,
            self.expansion_interaction(IndicatorGroupExpansionMessage::Toggle),
        )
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
}

type RowsBuilder<'view> = Rc<dyn Fn() -> Vec<GroupIndicator<'view>> + 'view>;

pub struct IndicatorGroupContent<'view> {
    pub(crate) header: IndicatorGroupHeader<'view>,
    rows: RowsBuilder<'view>,
    own_sources: NodeSources<'view>,
    row_sources: NodeSources<'view>,
}

impl<'view> IndicatorGroupContent<'view> {
    pub fn expandable(
        family: IndicatorGroupFamily,
        headline_indicator: GroupIndicator<'view>,
        rows: impl Fn() -> Vec<GroupIndicator<'view>> + 'view,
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
        rows: impl Fn() -> Vec<GroupIndicator<'view>> + 'view,
    ) -> Self {
        Self {
            header: IndicatorGroupHeader::instance(group_identity, group_title, headline_indicator),
            rows: Rc::new(rows),
            own_sources: no_sources(),
            row_sources: no_sources(),
        }
    }

    #[must_use]
    pub fn identity(&self) -> &IndicatorGroupIdentity {
        &self.header.group_identity
    }

    #[must_use]
    pub fn family(&self) -> IndicatorGroupFamily {
        self.header.group_identity.family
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

    #[must_use]
    pub fn with_row_sources(
        self,
        row_sources: impl Fn(&Config) -> Subscription<PanelMenusMessage> + 'view,
    ) -> Self {
        Self {
            row_sources: Rc::new(row_sources),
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
            header: self.header.forwards_scroll(scroll_does, on_scroll),
            ..self
        }
    }
}
