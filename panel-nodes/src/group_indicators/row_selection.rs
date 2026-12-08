use crate::group_indicators::node_tree::PinState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowSelection {
    Listed,
    Pinned,
}

impl RowSelection {
    #[must_use]
    pub fn admits(self, pin: PinState) -> bool {
        match self {
            RowSelection::Listed => true,
            RowSelection::Pinned => pin == PinState::Pinned,
        }
    }
}
