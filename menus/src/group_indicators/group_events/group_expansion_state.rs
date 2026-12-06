use std::collections::HashSet;

use corredo::transitions::ExpansionState;
use sottomano_surfaces::indicator_group_identity::IndicatorGroupIdentity;

#[derive(Debug, Clone, Copy)]
pub enum IndicatorGroupExpansionMessage {
    Toggle,
    Expand,
    Collapse,
}

#[derive(Default)]
pub struct GroupExpansions {
    expanded: HashSet<IndicatorGroupIdentity>,
}

impl GroupExpansions {
    #[must_use]
    pub fn state_of(&self, group: &IndicatorGroupIdentity) -> ExpansionState {
        if self.expanded.contains(group) {
            ExpansionState::Expanded
        } else {
            ExpansionState::Collapsed
        }
    }

    #[must_use]
    pub fn expanded(&self) -> &HashSet<IndicatorGroupIdentity> {
        &self.expanded
    }

    pub fn update(
        &mut self,
        group: IndicatorGroupIdentity,
        message: IndicatorGroupExpansionMessage,
    ) {
        match (message, self.state_of(&group)) {
            (
                IndicatorGroupExpansionMessage::Expand | IndicatorGroupExpansionMessage::Toggle,
                ExpansionState::Collapsed,
            ) => {
                self.expanded.insert(group);
            }
            (
                IndicatorGroupExpansionMessage::Collapse | IndicatorGroupExpansionMessage::Toggle,
                ExpansionState::Expanded,
            ) => {
                self.expanded.remove(&group);
            }
            (IndicatorGroupExpansionMessage::Expand, ExpansionState::Expanded)
            | (IndicatorGroupExpansionMessage::Collapse, ExpansionState::Collapsed) => {}
        }
    }

    pub fn collapse_all(&mut self) {
        self.expanded.clear();
    }
}
