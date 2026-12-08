pub mod idle_pause_groups;
pub mod login_session_group;
pub mod menu_routing;
pub mod tray_group;

use sottomano_panel_nodes::group_indicators::node_tree::PinState;

use self::{
    idle_pause_groups::IdlePauseGroups, login_session_group::LoginSessionGroup,
    tray_group::TrayGroup,
};

#[derive(Default)]
pub struct SessionMenu {
    pub idle_pause_groups: IdlePauseGroups,
    pub login_session_group: LoginSessionGroup,
    pub tray_group: TrayGroup,
}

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
