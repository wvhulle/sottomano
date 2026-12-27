pub mod action_family_group;
pub mod menu_routing;

use std::collections::BTreeMap;

use sottomano_panel_nodes::group_indicators::node_tree::BusLink;
use sottomano_system_readings::{
    login_session_presence::{
        logind_action_permissions::Permissions, session_power_actions::ActionFamily,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};

use self::action_family_group::ActionFamilyGroup;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerMenuPresence {
    Shown,
    Hidden,
}

pub struct SessionPowerMenu {
    pub permissions: Permissions,
    pub system_bus: BusLink<SystemBus>,
    pub family_groups: BTreeMap<ActionFamily, ActionFamilyGroup>,
}

impl Default for SessionPowerMenu {
    fn default() -> Self {
        Self {
            permissions: Permissions::default(),
            system_bus: BusLink::Connecting,
            family_groups: [
                ActionFamily::Locking,
                ActionFamily::Sleeping,
                ActionFamily::Shutdown,
                ActionFamily::Session,
            ]
            .into_iter()
            .map(|family| (family, ActionFamilyGroup::from(family)))
            .collect(),
        }
    }
}

impl SessionPowerMenu {
    #[must_use]
    pub fn menu_presence(&self) -> PowerMenuPresence {
        if self.permissions.allowed.is_empty() {
            return PowerMenuPresence::Hidden;
        }
        PowerMenuPresence::Shown
    }
}
