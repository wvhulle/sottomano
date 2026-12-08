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
    caldav_group::CaldavGroup, clock_group::ClockGroup, location_group::LocationGroup,
    notification_group::NotificationGroup, quiet_schedule_group::QuietScheduleGroup,
    session_focus_group::SessionFocusGroup, weather_group::WeatherGroup,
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
            clock_group: ClockGroup::new(config),
            caldav_group: CaldavGroup::new(secrets),
            weather_group: WeatherGroup::default(),
            location_group: LocationGroup::default(),
            quiet_schedule_group: QuietScheduleGroup::default(),
            notification_group: NotificationGroup::default(),
            session_focus_group: SessionFocusGroup::started_at(
                &config.panel_menus.agenda.session_focus,
                clock,
            ),
        }
    }
}
