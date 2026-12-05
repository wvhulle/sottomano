use std::iter::once;

use corredo::transitions::ExpansionState;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{CardHeader, HoverTarget, MouseGesture, PressAction},
};

use super::{HandleScrollForwarding, IndicatorGroupContent};
use crate::group_indicators::group_indicator::{GroupIndicator, RowHoverCard};

impl<'view> IndicatorGroupContent<'view> {
    pub fn with_hovered_indicator<Read>(
        &self,
        target: &HoverTarget,
        read: impl FnOnce(&GroupIndicator<'view>) -> Read,
    ) -> Option<Read> {
        match target.headline_group() {
            Some(group_identity) if *group_identity == self.group_identity => {
                Some(read(&self.headline_indicator))
            }
            Some(_) => None,
            None => {
                let indicator_key = target.indicator_key()?;
                if indicator_key.group != self.group_identity {
                    return None;
                }
                self.listing()
                    .into_indicators()
                    .find(|indicator| indicator.indicator_name() == indicator_key.name)
                    .map(|indicator| read(&indicator))
            }
        }
    }

    #[must_use]
    pub fn hover_card(
        &self,
        target: &HoverTarget,
        expansion_state: ExpansionState,
        clock: Clock,
    ) -> Option<RowHoverCard> {
        let sections = match target.headline_group() {
            Some(group_identity) if *group_identity == self.group_identity => self
                .headline_indicator
                .card_with_extra_actions(clock, self.handle_actions(expansion_state)),
            Some(_) => return None,
            None => {
                self.with_hovered_indicator(target, |indicator| indicator.card_with_actions(clock))?
            }
        };
        let header = match target {
            HoverTarget::PinnedOnPanel(panel_pin) => CardHeader::Pinned {
                group_title: self.group_title.clone(),
                pin: panel_pin.clone(),
            },
            HoverTarget::Indicator(_)
            | HoverTarget::GroupHeadline(_)
            | HoverTarget::GroupMenu(_)
            | HoverTarget::WindowTopMenu(_)
            | HoverTarget::Window(_)
            | HoverTarget::Workspace(_)
            | HoverTarget::WorkspaceOrder
            | HoverTarget::WorkspaceFolding => CardHeader::Unheaded,
        };
        Some(RowHoverCard { sections, header })
    }

    pub(crate) fn handle_actions(&self, expansion_state: ExpansionState) -> Vec<PressAction> {
        let face_actions = self.headline_indicator.press_actions();
        let expansion_action = PressAction::group_handle(expansion_state);
        let scroll_action = match &self.scroll_forwarding {
            HandleScrollForwarding::Forwarded { scroll_does, .. } => {
                Some(PressAction::new(MouseGesture::Scroll, *scroll_does))
            }
            HandleScrollForwarding::NotForwarded => None,
        };
        let handle_actions: Vec<PressAction> = once(expansion_action)
            .chain(scroll_action)
            .filter(|handle_action| {
                face_actions
                    .iter()
                    .all(|face_action| face_action.gesture != handle_action.gesture)
            })
            .collect();
        face_actions.into_iter().chain(handle_actions).collect()
    }
}
