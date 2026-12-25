pub mod clipboard_group;
pub mod idle_pause_groups;
pub mod login_session_group;
pub mod menu_routing;
pub mod tray_group;

use self::{
    clipboard_group::ClipboardGroup, idle_pause_groups::IdlePauseGroups,
    login_session_group::LoginSessionGroup, tray_group::TrayGroup,
};

#[derive(Default)]
pub struct SessionMenu {
    pub clipboard_group: ClipboardGroup,
    pub idle_pause_groups: IdlePauseGroups,
    pub login_session_group: LoginSessionGroup,
    pub tray_group: TrayGroup,
}
