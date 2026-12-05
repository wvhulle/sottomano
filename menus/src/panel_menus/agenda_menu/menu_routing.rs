use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::IndicatorGroupFamily,
    notification_toasts::toast_messages::{NotificationMessage, ToastPreferenceMessage},
};
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::DesktopBuses;
use sottomano_toml_config::Config;

use super::{
    AgendaMenu,
    caldav_group::CaldavMessage,
    clock_group::{ClockInteraction, ClockMessage},
    location_group::{LocationInteraction, LocationMessage},
    notification_group,
    notification_group::NotificationGroupMessage,
    quiet_schedule_group::{QuietChange, QuietScheduleGroup, QuietScheduleMessage, QuietUpdate},
    session_focus_group::{SessionFocusGroup, SessionFocusMessage},
    weather_group::{WeatherBusRequest, WeatherInteraction, WeatherMessage},
};
use crate::{
    group_indicators::indicator_group_interaction::IndicatorGroupInteraction,
    group_menus::group_source_demand::GroupSourceDemand,
    panel_menus::{
        menu_routing::{PanelMenusInteraction, PanelMenusMessage},
        menu_update::{MenuUpdate, ShellRequest},
    },
};

#[derive(Debug)]
pub enum AgendaMenuMessage {
    Weather(WeatherMessage),
    Location(LocationMessage),
    Caldav(CaldavMessage),
    Clock(ClockMessage),
    NotificationGroup(NotificationGroupMessage),
    QuietSchedule(QuietScheduleMessage),
    SessionFocus(SessionFocusMessage),
    QuietChanged(QuietChange),
}

#[derive(Debug, Clone)]
pub enum AgendaMenuInteraction {
    Weather(WeatherInteraction),
    Location(LocationInteraction),
    Clock(ClockInteraction),
    NotificationGroup(NotificationGroupMessage),
    QuietSchedule(QuietScheduleMessage),
    SessionFocus(SessionFocusMessage),
}

impl AgendaMenu {
    pub fn update(
        &mut self,
        message: AgendaMenuMessage,
        clock: Clock,
        config: &Config,
    ) -> MenuUpdate<AgendaMenuMessage> {
        match message {
            AgendaMenuMessage::Weather(delivery) => {
                MenuUpdate::from(self.weather_group.update(delivery, clock))
                    .map(AgendaMenuMessage::Weather)
            }
            AgendaMenuMessage::Location(delivery) => {
                MenuUpdate::from(self.location_group.update(delivery, clock))
                    .map(AgendaMenuMessage::Location)
            }
            AgendaMenuMessage::Caldav(delivery) => {
                MenuUpdate::from(self.caldav_group.update(delivery, clock))
                    .map(AgendaMenuMessage::Caldav)
            }
            AgendaMenuMessage::Clock(delivery) => {
                MenuUpdate::from(self.clock_group.update(delivery, clock))
                    .map(AgendaMenuMessage::Clock)
            }
            AgendaMenuMessage::NotificationGroup(delivery) => {
                match self.notification_group.update(delivery) {
                    notification_group::Action::Run(task) => {
                        MenuUpdate::from(task.map(AgendaMenuMessage::NotificationGroup))
                    }
                    notification_group::Action::ToggleAlertSound => MenuUpdate::from(
                        ShellRequest::Notification(NotificationMessage::Preference(
                            ToastPreferenceMessage::ToggleAlertSound,
                        )),
                    ),
                    notification_group::Action::ToggleDoNotDisturb => self.update(
                        AgendaMenuMessage::QuietSchedule(QuietScheduleMessage::ToggleQuietNow),
                        clock,
                        config,
                    ),
                }
            }
            AgendaMenuMessage::QuietSchedule(delivery) => {
                let QuietUpdate { task, change } =
                    self.quiet_schedule_group.update(delivery, clock);
                MenuUpdate::from(Task::batch([
                    task.map(AgendaMenuMessage::QuietSchedule),
                    Task::done(AgendaMenuMessage::QuietChanged(change)),
                ]))
            }
            AgendaMenuMessage::SessionFocus(delivery) => {
                MenuUpdate::from(self.session_focus_group.update(
                    delivery,
                    &config.panel_menus.agenda.session_focus,
                    clock,
                ))
                .map(AgendaMenuMessage::SessionFocus)
            }
            AgendaMenuMessage::QuietChanged(_) => Task::none().into(),
        }
    }

    pub fn interact(
        &mut self,
        interaction: AgendaMenuInteraction,
        config: &Config,
        clock: Clock,
    ) -> MenuUpdate<AgendaMenuMessage> {
        match interaction {
            AgendaMenuInteraction::Weather(interaction) => {
                MenuUpdate::from(self.weather_group.interact(interaction))
                    .map(AgendaMenuMessage::Weather)
            }
            AgendaMenuInteraction::Location(interaction) => {
                MenuUpdate::from(self.location_group.interact(interaction))
                    .map(AgendaMenuMessage::Location)
            }
            AgendaMenuInteraction::Clock(interaction) => {
                MenuUpdate::from(self.clock_group.interact(interaction))
                    .map(AgendaMenuMessage::Clock)
            }
            AgendaMenuInteraction::NotificationGroup(interaction) => self.update(
                AgendaMenuMessage::NotificationGroup(interaction),
                clock,
                config,
            ),
            AgendaMenuInteraction::QuietSchedule(interaction) => {
                self.update(AgendaMenuMessage::QuietSchedule(interaction), clock, config)
            }
            AgendaMenuInteraction::SessionFocus(interaction) => {
                self.update(AgendaMenuMessage::SessionFocus(interaction), clock, config)
            }
        }
    }

    pub fn load(&self, clock: Clock) -> Task<AgendaMenuMessage> {
        Task::batch([
            SessionFocusGroup::load(clock).map(AgendaMenuMessage::SessionFocus),
            QuietScheduleGroup::load().map(AgendaMenuMessage::QuietSchedule),
        ])
    }

    pub fn subscription(
        &self,
        buses: Option<&DesktopBuses>,
        config: &Config,
        source_demand: impl Fn(IndicatorGroupFamily) -> GroupSourceDemand,
    ) -> Subscription<AgendaMenuMessage> {
        Subscription::batch([
            self.weather_group
                .subscription(buses, source_demand(IndicatorGroupFamily::Weather))
                .map(AgendaMenuMessage::Weather),
            self.location_group
                .subscription()
                .map(AgendaMenuMessage::Location),
            self.caldav_group
                .subscription(&config.panel_menus.agenda.caldav, buses)
                .map(AgendaMenuMessage::Caldav),
            self.clock_group
                .subscription(config, GroupSourceDemand::on_panel())
                .map(AgendaMenuMessage::Clock),
            SessionFocusGroup::subscription(&config.panel_menus.agenda.session_focus)
                .map(AgendaMenuMessage::SessionFocus),
        ])
    }

    pub fn bus_subscription(&self, buses: &DesktopBuses) -> Subscription<AgendaMenuMessage> {
        Subscription::batch([
            QuietScheduleGroup::resume_subscription(buses).map(AgendaMenuMessage::QuietSchedule),
            SessionFocusGroup::sleep_subscription(buses).map(AgendaMenuMessage::SessionFocus),
        ])
    }
}

#[derive(Debug, Clone, Copy)]
pub enum AgendaMenuBusRequest {
    Weather(WeatherBusRequest),
}

impl TryFrom<AgendaMenuInteraction> for AgendaMenuBusRequest {
    type Error = AgendaMenuInteraction;

    fn try_from(interaction: AgendaMenuInteraction) -> Result<Self, Self::Error> {
        match interaction {
            AgendaMenuInteraction::Weather(WeatherInteraction::OnBuses(request)) => {
                Ok(Self::Weather(request))
            }
            local => Err(local),
        }
    }
}

impl AgendaMenu {
    pub fn on_buses(
        &mut self,
        request: AgendaMenuBusRequest,
        buses: &DesktopBuses,
    ) -> MenuUpdate<AgendaMenuMessage> {
        match request {
            AgendaMenuBusRequest::Weather(request) => {
                MenuUpdate::from(self.weather_group.on_buses(request, buses))
                    .map(AgendaMenuMessage::Weather)
            }
        }
    }
}

impl From<AgendaMenuInteraction> for IndicatorGroupInteraction {
    fn from(interaction: AgendaMenuInteraction) -> Self {
        IndicatorGroupInteraction::from(PanelMenusInteraction::Agenda(interaction))
    }
}

impl From<WeatherInteraction> for IndicatorGroupInteraction {
    fn from(interaction: WeatherInteraction) -> Self {
        IndicatorGroupInteraction::from(AgendaMenuInteraction::Weather(interaction))
    }
}

impl From<LocationInteraction> for IndicatorGroupInteraction {
    fn from(interaction: LocationInteraction) -> Self {
        IndicatorGroupInteraction::from(AgendaMenuInteraction::Location(interaction))
    }
}

impl From<ClockInteraction> for IndicatorGroupInteraction {
    fn from(interaction: ClockInteraction) -> Self {
        IndicatorGroupInteraction::from(AgendaMenuInteraction::Clock(interaction))
    }
}

impl From<NotificationGroupMessage> for IndicatorGroupInteraction {
    fn from(interaction: NotificationGroupMessage) -> Self {
        IndicatorGroupInteraction::from(AgendaMenuInteraction::NotificationGroup(interaction))
    }
}

impl From<QuietScheduleMessage> for IndicatorGroupInteraction {
    fn from(interaction: QuietScheduleMessage) -> Self {
        IndicatorGroupInteraction::from(AgendaMenuInteraction::QuietSchedule(interaction))
    }
}

impl From<SessionFocusMessage> for IndicatorGroupInteraction {
    fn from(interaction: SessionFocusMessage) -> Self {
        IndicatorGroupInteraction::from(AgendaMenuInteraction::SessionFocus(interaction))
    }
}

impl From<WeatherMessage> for PanelMenusMessage {
    fn from(message: WeatherMessage) -> Self {
        PanelMenusMessage::Agenda(AgendaMenuMessage::Weather(message))
    }
}

impl From<LocationMessage> for PanelMenusMessage {
    fn from(message: LocationMessage) -> Self {
        PanelMenusMessage::Agenda(AgendaMenuMessage::Location(message))
    }
}

impl From<CaldavMessage> for PanelMenusMessage {
    fn from(message: CaldavMessage) -> Self {
        PanelMenusMessage::Agenda(AgendaMenuMessage::Caldav(message))
    }
}

impl From<ClockMessage> for PanelMenusMessage {
    fn from(message: ClockMessage) -> Self {
        PanelMenusMessage::Agenda(AgendaMenuMessage::Clock(message))
    }
}

impl From<NotificationGroupMessage> for PanelMenusMessage {
    fn from(message: NotificationGroupMessage) -> Self {
        PanelMenusMessage::Agenda(AgendaMenuMessage::NotificationGroup(message))
    }
}

impl From<QuietScheduleMessage> for PanelMenusMessage {
    fn from(message: QuietScheduleMessage) -> Self {
        PanelMenusMessage::Agenda(AgendaMenuMessage::QuietSchedule(message))
    }
}

impl From<SessionFocusMessage> for PanelMenusMessage {
    fn from(message: SessionFocusMessage) -> Self {
        PanelMenusMessage::Agenda(AgendaMenuMessage::SessionFocus(message))
    }
}
