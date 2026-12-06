pub mod idle_pause_groups;
pub mod login_session_group;
pub mod menu_routing;
pub mod tray_group;

use sottomano_surfaces::icon_catalog::drawable_icon_catalog::IconCatalog;
use sottomano_system_readings::desktop_windows_apps::window_edge_placement::WindowOwner;

use self::{
    idle_pause_groups::IdlePauseGroups,
    login_session_group::LoginSessionGroup,
    tray_group::{TrayGroup, TrayPanel},
};
use crate::group_indicators::panel_node::{ErasedGroup, ErasedNode};

#[derive(Default)]
pub struct SessionMenu {
    pub idle_pause_groups: IdlePauseGroups,
    pub login_session_group: LoginSessionGroup,
    pub tray_group: TrayGroup,
}

impl SessionMenu {
    #[must_use]
    pub fn group_nodes<'model>(
        &'model self,
        icon_catalog: &'model IconCatalog,
        window_matches: impl Fn(&WindowOwner) -> bool + Copy + 'model,
    ) -> Vec<ErasedNode<'model>> {
        vec![
            ErasedGroup(&self.idle_pause_groups).into(),
            ErasedGroup(&self.login_session_group).into(),
            ErasedGroup(TrayPanel {
                tray: &self.tray_group,
                icon_catalog,
                window_matches,
            })
            .into(),
        ]
    }
}
