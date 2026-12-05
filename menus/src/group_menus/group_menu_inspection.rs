use corredo::popovers::{NestedMenuAction, NestedMenuPresentation, NestedMenuState};
use sottomano_surfaces::hover_cards::IndicatorKey;

use crate::{group_indicators::panel_node::NodeKey, group_menus::group_menu_state::GroupMenuTopic};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum ShownTopic {
    #[default]
    Nothing,
    Topic(GroupMenuTopic),
}

#[derive(Debug, Clone, Default, PartialEq)]
enum RowInspection {
    #[default]
    Nothing,
    Row(IndicatorKey),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GroupMenuInspection {
    shown_topic: ShownTopic,
    pub cascade: NestedMenuState<NodeKey>,
    row: RowInspection,
}

impl GroupMenuInspection {
    fn showing(&mut self, menu: GroupMenuTopic) {
        if self.shown_topic != ShownTopic::Topic(menu) {
            *self = Self {
                shown_topic: ShownTopic::Topic(menu),
                ..Self::default()
            };
        }
    }

    pub(crate) fn perform(&mut self, menu: GroupMenuTopic, action: NestedMenuAction<NodeKey>) {
        self.showing(menu);
        match &action {
            NestedMenuAction::Scrolled { .. } => self.row = RowInspection::Nothing,
            NestedMenuAction::Opened(open_submenus) => {
                if *open_submenus != self.cascade.open_submenus {
                    self.row = RowInspection::Nothing;
                }
            }
        }
        self.cascade.perform(action);
    }

    pub(crate) fn inspect_row(&mut self, menu: GroupMenuTopic, indicator: IndicatorKey) {
        if self.shown_topic == ShownTopic::Topic(menu) {
            self.row = RowInspection::Row(indicator);
        }
    }

    pub(crate) fn adopt(&mut self, presentation: NestedMenuPresentation) {
        self.cascade.adopt(presentation);
    }

    pub(crate) fn close(&mut self) {
        *self = Self::default();
    }

    #[must_use]
    pub fn open_nodes(&self, menu: GroupMenuTopic) -> &[NodeKey] {
        if self.shown_topic == ShownTopic::Topic(menu) {
            &self.cascade.open_submenus
        } else {
            &[]
        }
    }

    pub(crate) fn close_topic(&mut self, menu: GroupMenuTopic) {
        if self.shown_topic == ShownTopic::Topic(menu) {
            self.cascade.close();
        }
    }

    #[must_use]
    pub fn inspected_indicator(&self, menu: GroupMenuTopic) -> Option<&IndicatorKey> {
        if self.shown_topic != ShownTopic::Topic(menu) {
            return None;
        }
        match &self.row {
            RowInspection::Row(indicator) => Some(indicator),
            RowInspection::Nothing => None,
        }
    }
}
