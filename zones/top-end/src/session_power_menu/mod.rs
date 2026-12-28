use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, MenuGroup, panel_node::PanelNode,
};
use sottomano_surfaces::menu_handles::group_menu_topic::GroupMenuTopic;
use sottomano_system_readings::{
    login_session_presence::{
        logind_action_permissions::Permissions, session_power_actions::ActionFamily,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};

use self::{
    action_family_group::{ActionFamilyGroup, PowerMenuReadings},
    menu_routing::SessionPowerMenuMessage,
};

pub mod action_family_group;
pub mod menu_routing;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerMenuPresence {
    Shown,
    Hidden,
}

pub struct SessionPowerMenu {
    pub system_bus: BusLink<SystemBus>,
    pub permissions: Permissions,
    pub groups: BTreeMap<ActionFamily, Box<dyn MenuGroup<SessionPowerMenu>>>,
}

impl Default for SessionPowerMenu {
    fn default() -> Self {
        Self {
            system_bus: BusLink::Connecting,
            permissions: Permissions::default(),
            groups: [
                ActionFamily::Locking,
                ActionFamily::Sleeping,
                ActionFamily::Shutdown,
                ActionFamily::Session,
            ]
            .into_iter()
            .map(
                |family| -> (ActionFamily, Box<dyn MenuGroup<SessionPowerMenu>>) {
                    (family, Box::new(ActionFamilyGroup::from(family)))
                },
            )
            .collect(),
        }
    }
}

impl Index<ActionFamily> for SessionPowerMenu {
    type Output = dyn MenuGroup<SessionPowerMenu>;

    fn index(&self, key: ActionFamily) -> &Self::Output {
        self.groups[&key].as_ref()
    }
}

impl Display for SessionPowerMenu {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(GroupMenuTopic::SessionPower.title())
    }
}

impl PanelNode for SessionPowerMenu {
    type ChildKey = ActionFamily;
    type Child = dyn MenuGroup<SessionPowerMenu>;
    type ChildMessage = SessionPowerMenuMessage;
    type ChildInput<'parent> = PowerMenuReadings<'parent>;
    type Message = SessionPowerMenuMessage;

    fn child_keys(&self) -> impl Iterator<Item = ActionFamily> {
        self.groups.keys().copied()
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
