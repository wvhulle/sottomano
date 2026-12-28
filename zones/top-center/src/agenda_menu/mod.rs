use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_panel_nodes::group_indicators::node_tree::{MenuGroup, panel_node::PanelNode};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::latest_source_value::LatestSourceValue,
    menu_handles::{group_menu_topic::GroupMenuTopic, menu_group_keys::AgendaGroupKey},
};
use sottomano_system_readings::weather::situo_location_fix::LocationUpdateSource;
use sottomano_toml_config::{Config, SecretPaths};

use self::{
    caldav_group::CaldavGroup,
    clock_group::ClockGroup,
    location_group::LocationGroup,
    menu_routing::AgendaMenuMessage,
    notification_group::{NotificationGroup, pending_notifications::NotificationStatus},
    quiet_schedule_group::{QuietScheduleGroup, quiet_schedule_control::QuietScheduleControl},
    session_focus_group::{SessionFocusGroup, SessionFocusState},
    weather_group::WeatherGroup,
};

pub mod caldav_group;
pub mod clock_group;
pub mod location_group;
pub mod menu_routing;
pub mod notification_group;
pub mod quiet_schedule_group;
pub mod session_focus_group;
pub mod weather_group;

pub struct AgendaMenu {
    pub quiet_schedule: QuietScheduleControl,
    pub session_focus: SessionFocusState,
    pub groups: BTreeMap<AgendaGroupKey, Box<dyn MenuGroup<AgendaMenu>>>,
}

#[derive(Clone, Copy)]
pub struct AgendaParentState<'parent> {
    pub location: &'parent LatestSourceValue<LocationUpdateSource>,
    pub notification_status: NotificationStatus,
    pub clock: Clock,
}

#[derive(Clone, Copy)]
pub struct AgendaInput<'menu> {
    pub location: &'menu LatestSourceValue<LocationUpdateSource>,
    pub notification_status: NotificationStatus,
    pub quiet_schedule: &'menu QuietScheduleControl,
    pub session_focus: &'menu SessionFocusState,
    pub config: &'menu Config,
    pub clock: Clock,
}

impl<'parent> AgendaParentState<'parent> {
    const fn menu_input(
        self,
        quiet_schedule: &'parent QuietScheduleControl,
        session_focus: &'parent SessionFocusState,
        config: &'parent Config,
    ) -> AgendaInput<'parent> {
        AgendaInput {
            location: self.location,
            notification_status: self.notification_status,
            quiet_schedule,
            session_focus,
            config,
            clock: self.clock,
        }
    }
}

impl AgendaMenu {
    #[must_use]
    pub fn new(config: &Config, secrets: &SecretPaths, clock: Clock) -> Self {
        let groups: [(AgendaGroupKey, Box<dyn MenuGroup<AgendaMenu>>); 7] = [
            (
                AgendaGroupKey::Clock,
                Box::new(ClockGroup::new(&AgendaGroupKey::Clock, config)),
            ),
            (AgendaGroupKey::Caldav, Box::new(CaldavGroup::new(secrets))),
            (AgendaGroupKey::Weather, Box::<WeatherGroup>::default()),
            (AgendaGroupKey::Location, Box::<LocationGroup>::default()),
            (
                AgendaGroupKey::QuietSchedule,
                Box::<QuietScheduleGroup>::default(),
            ),
            (
                AgendaGroupKey::Notification,
                Box::<NotificationGroup>::default(),
            ),
            (
                AgendaGroupKey::SessionFocus,
                Box::<SessionFocusGroup>::default(),
            ),
        ];
        Self {
            quiet_schedule: QuietScheduleControl::default(),
            session_focus: SessionFocusState::started_at(
                &config.panel_menus.agenda.focus_session,
                clock,
            ),
            groups: BTreeMap::from(groups),
        }
    }
}

impl Index<AgendaGroupKey> for AgendaMenu {
    type Output = dyn MenuGroup<AgendaMenu>;

    fn index(&self, key: AgendaGroupKey) -> &Self::Output {
        self.groups[&key].as_ref()
    }
}

impl Display for AgendaMenu {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(GroupMenuTopic::Agenda.title())
    }
}

impl PanelNode for AgendaMenu {
    type ChildKey = AgendaGroupKey;
    type Child = dyn MenuGroup<AgendaMenu>;
    type ChildMessage = AgendaMenuMessage;
    type ChildInput<'parent> = AgendaInput<'parent>;
    type Message = AgendaMenuMessage;

    fn child_keys(&self) -> impl Iterator<Item = AgendaGroupKey> {
        self.groups.keys().copied()
    }
}
