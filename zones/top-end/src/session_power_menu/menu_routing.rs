use iced::Task;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, MenuNode, NodeAction, NodeStateMessage, Presence, change_groups,
};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::login_session_presence::{
    logind_action_permissions::{self, Permissions},
    session_power_actions::ActionFamily,
};
use sottomano_toml_config::Config;

use super::{
    SessionPowerMenu,
    action_family_group::{ActionFamilyMessage, PowerMenuReadings},
};
use crate::{TopEndParentState, TopEndZone};

#[derive(Debug, Clone)]
pub enum SessionPowerMenuMessage {
    Family(ActionFamily, ActionFamilyMessage),
    PermissionsLoaded(Permissions),
    Shared(NodeStateMessage),
}

impl MenuNode for SessionPowerMenu {
    type Zone = TopEndZone;

    fn presence(&self) -> Presence {
        if self.permissions.allowed.is_empty() {
            Presence::Unlisted
        } else {
            Presence::Listed
        }
    }

    fn child_input<'node>(
        &'node self,
        parent_state: TopEndParentState<'node>,
        _config: &'node Config,
    ) -> Self::ChildInput<'node> {
        PowerMenuReadings {
            permissions: &self.permissions,
            idle_chain: parent_state.idle_chain,
        }
    }

    fn update(
        &mut self,
        message: SessionPowerMenuMessage,
        parent_state: TopEndParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SessionPowerMenuMessage> {
        let idle_chain = parent_state.idle_chain;

        let readings = PowerMenuReadings {
            permissions: &self.permissions,
            idle_chain,
        };
        match message {
            SessionPowerMenuMessage::Family(family, _) => match self.groups.get_mut(&family) {
                Some(group) => group.update(family, message, readings, config, clock),
                None => NodeAction::None,
            },
            SessionPowerMenuMessage::PermissionsLoaded(permissions) => {
                self.permissions = permissions;
                NodeAction::None
            }
            SessionPowerMenuMessage::Shared(shared) => {
                self.system_bus.adopt(&shared);
                let permissions_read = match (&shared, &self.system_bus) {
                    (NodeStateMessage::BusConnectionChanged(_), BusLink::Connected(system_bus)) => {
                        NodeAction::Run(Task::perform(
                            logind_action_permissions::read(
                                system_bus.clone(),
                                self.groups
                                    .keys()
                                    .flat_map(|family| family.actions().iter().copied())
                                    .collect(),
                            ),
                            SessionPowerMenuMessage::PermissionsLoaded,
                        ))
                    }
                    _ => NodeAction::None,
                };
                let groups_changed = change_groups(&mut self.groups, |family, group| {
                    group.state_changed(family, shared.clone(), readings, config, clock)
                });
                NodeAction::Batch(vec![permissions_read, groups_changed])
            }
        }
    }
}
