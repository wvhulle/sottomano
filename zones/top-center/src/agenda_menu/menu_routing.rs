use sottomano_panel_nodes::group_indicators::node_tree::{
    MenuNode, NodeAction, NodeStateMessage, share_state_change,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, menu_handles::menu_group_keys::AgendaGroupKey,
};
use sottomano_toml_config::Config;

use super::{
    AgendaInput, AgendaMenu, AgendaParentState, caldav_group::CaldavMessage,
    clock_group::ClockMessage, location_group::LocationMessage,
    notification_group::NotificationGroupMessage, quiet_schedule_group::QuietScheduleMessage,
    session_focus_group::SessionFocusMessage, weather_group::WeatherMessage,
};
use crate::TopCenterZone;

#[derive(Debug, Clone)]
pub enum AgendaMenuMessage {
    LocationRenewed,
    Clock(ClockMessage),
    Caldav(CaldavMessage),
    Weather(WeatherMessage),
    Location(LocationMessage),
    QuietSchedule(QuietScheduleMessage),
    Notification(NotificationGroupMessage),
    SessionFocus(SessionFocusMessage),
    Shared(NodeStateMessage),
}

impl MenuNode for AgendaMenu {
    type Zone = TopCenterZone;

    fn child_input<'node>(
        &'node self,
        parent_state: AgendaParentState<'node>,
        config: &'node Config,
    ) -> Self::ChildInput<'node> {
        parent_state.menu_input(config)
    }

    fn update(
        &mut self,
        message: AgendaMenuMessage,
        parent_state: AgendaParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<AgendaMenuMessage> {
        let input = parent_state.menu_input(config);
        let key = match &message {
            AgendaMenuMessage::Clock(_) => AgendaGroupKey::Clock,
            AgendaMenuMessage::Caldav(_) => AgendaGroupKey::Caldav,
            AgendaMenuMessage::Weather(_) => AgendaGroupKey::Weather,
            AgendaMenuMessage::Location(_) => AgendaGroupKey::Location,
            AgendaMenuMessage::QuietSchedule(_) => AgendaGroupKey::QuietSchedule,
            AgendaMenuMessage::Notification(_) => AgendaGroupKey::Notification,
            AgendaMenuMessage::SessionFocus(_) => AgendaGroupKey::SessionFocus,
            AgendaMenuMessage::LocationRenewed => {
                return match self.groups.get_mut(&AgendaGroupKey::Location) {
                    Some(group) => {
                        group.menu_reading_changed(AgendaGroupKey::Location, input, config, clock)
                    }
                    None => NodeAction::None,
                };
            }
            AgendaMenuMessage::Shared(shared) => {
                return share_state_change(&mut self.groups, shared, input, config, clock);
            }
        };
        match self.groups.get_mut(&key) {
            Some(group) => group.update(key, message, input, config, clock),
            None => NodeAction::None,
        }
    }
}

impl<'parent> AgendaParentState<'parent> {
    #[must_use]
    pub const fn menu_input(self, config: &'parent Config) -> AgendaInput<'parent> {
        AgendaInput {
            location: self.location,
            notification_status: self.notification_status,
            quiet_schedule: self.quiet_schedule,
            session_focus: self.session_focus,
            config,
            clock: self.clock,
        }
    }
}
