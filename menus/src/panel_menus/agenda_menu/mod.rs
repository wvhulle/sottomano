use self::{
    caldav_group::CaldavGroupNode, clock_group::ClockGroupNode, location_group::LocationGroupNode,
    notification_group::NotificationGroupNode, quiet_schedule_group::QuietScheduleGroupNode,
    session_focus_group::SessionFocusGroupNode, weather_group::WeatherGroupNode,
};
use crate::{
    group_indicators::panel_node::BoxedNode, group_menus::group_menu_state::GroupMenuState,
};
pub mod caldav_group;
pub mod clock_group;
pub mod location_group;
pub mod menu_routing;
pub mod notification_group;
pub mod quiet_schedule_group;
pub mod session_focus_group;
pub mod weather_group;

use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::{Config, SecretPaths};

use self::{
    caldav_group::CaldavGroup,
    clock_group::ClockGroup,
    location_group::LocationGroup,
    notification_group::{
        NotificationGroup, alert_sound_row::AlertSound,
        pending_notifications_row::NotificationStatus,
    },
    quiet_schedule_group::QuietScheduleGroup,
    session_focus_group::SessionFocusGroup,
    weather_group::WeatherGroup,
};

pub struct AgendaMenu {
    pub clock_group: ClockGroup,
    pub caldav_group: CaldavGroup,
    pub weather_group: WeatherGroup,
    pub location_group: LocationGroup,
    pub quiet_schedule_group: QuietScheduleGroup,
    pub notification_group: NotificationGroup,
    pub session_focus_group: SessionFocusGroup,
}

impl AgendaMenu {
    #[must_use]
    pub fn new(config: &Config, secrets: &SecretPaths, clock: Clock) -> Self {
        Self {
            clock_group: ClockGroup::default(),
            caldav_group: CaldavGroup::new(secrets),
            weather_group: WeatherGroup::default(),
            location_group: LocationGroup::default(),
            quiet_schedule_group: QuietScheduleGroup::default(),
            notification_group: NotificationGroup::default(),
            session_focus_group: SessionFocusGroup::started_at(
                &config.panel_menus.agenda.session_focus,
                clock.utc(),
            ),
        }
    }
}

impl AgendaMenu {
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
        notification_status: NotificationStatus,
        alert_sound: AlertSound,
    ) -> Vec<BoxedNode<'model>> {
        vec![
            Box::new(ClockGroupNode {
                clock_group: &self.clock_group,
                config,
                node_states,
            }),
            Box::new(CaldavGroupNode {
                caldav: &self.caldav_group,
                config,
                node_states,
            }),
            Box::new(WeatherGroupNode {
                weather: &self.weather_group,
                config,
                node_states,
            }),
            Box::new(LocationGroupNode {
                location_group: &self.location_group,
                config,
                node_states,
            }),
            Box::new(QuietScheduleGroupNode {
                quiet_schedule: &self.quiet_schedule_group,
                config,
                node_states,
            }),
            Box::new(NotificationGroupNode {
                status: notification_status,
                alert_sound,
                quiet_schedule: &self.quiet_schedule_group,
                config,
                node_states,
            }),
            Box::new(SessionFocusGroupNode {
                session_focus: &self.session_focus_group,
                config,
                node_states,
            }),
        ]
    }
}
