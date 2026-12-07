use std::borrow::Cow;

use sottomano_surfaces::{
    hover_cards::{
        CardHeader, HoverTarget, IndicatorKey, MouseGesture, PressAction,
        hover_card_body::{
            Section,
            hover_card_source_delivery::{AlertLine, HoverCard},
        },
    },
    indicator_group_identity::NodeName,
    menu_handles::{menu_pins::GroupMenuPin, node_key::NodeKey},
};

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

#[must_use]
pub fn hovered_card_key(target: &HoverTarget) -> Option<IndicatorKey> {
    match target.node_key()? {
        NodeKey::Row(indicator) => Some(indicator),
        NodeKey::Group(identity) => Some(IndicatorKey {
            name: Cow::Borrowed(identity.family.title()),
            group: identity,
        }),
        NodeKey::Menu(_)
        | NodeKey::Section { .. }
        | NodeKey::DbusMenuItem(_)
        | NodeKey::LauncherSubmenu(_) => None,
    }
}

impl NodeCard {
    #[must_use]
    pub fn described_hover_card(
        self,
        target: &HoverTarget,
        card_key: &IndicatorKey,
        alert_lines: Vec<AlertLine>,
    ) -> Option<HoverCard> {
        let header = match target {
            HoverTarget::PinnedOnPanel(panel_pin) => CardHeader::Pinned {
                group_title: NodeName::fixed(card_key.group.family.title()),
                pin: panel_pin.clone(),
            },
            HoverTarget::Node(_)
            | HoverTarget::Window(_)
            | HoverTarget::Workspace(_)
            | HoverTarget::WorkspaceOrder
            | HoverTarget::WorkspaceFolding => CardHeader::Unheaded,
        };
        let group_expansion_action = match target {
            HoverTarget::PinnedOnPanel(panel_pin)
                if matches!(panel_pin.entry, GroupMenuPin::Group(_))
                    && self
                        .press_actions
                        .iter()
                        .all(|press_action| press_action.gesture != MouseGesture::LeftClick) =>
            {
                vec![PressAction {
                    gesture: MouseGesture::LeftClick,
                    does: Cow::Borrowed("expand or collapse the group"),
                }]
            }
            HoverTarget::PinnedOnPanel(_)
            | HoverTarget::Node(_)
            | HoverTarget::Window(_)
            | HoverTarget::Workspace(_)
            | HoverTarget::WorkspaceOrder
            | HoverTarget::WorkspaceFolding => Vec::new(),
        };
        HoverCard::new(
            self.sections,
            self.press_actions
                .into_iter()
                .chain(group_expansion_action)
                .collect(),
            alert_lines,
            header,
        )
    }
}
