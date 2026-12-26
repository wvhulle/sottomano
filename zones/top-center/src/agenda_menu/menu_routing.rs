use std::iter;

use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription, Task,
    widget::{Column, Space, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        IndicatorKey, hover_card_body::shown_hover_card::HoverCard,
        latest_source_value::LatestSourceValue,
    },
    indicator_group_key::{IndicatorGroupFamily, NodeName},
    menu_handles::node_key::NodeKey,
};
use sottomano_system_readings::{
    system_protocol_clients::dbus_desktop_buses::SystemBus,
    weather::situo_location_fix::LocationUpdateSource,
};
use sottomano_toml_config::Config;

use super::{
    AgendaMenu,
    caldav_group::CaldavMessage,
    clock_group::ClockMessage,
    location_group::LocationMessage,
    notification_group::{
        DoNotDisturbMessage, NotificationFromParent, NotificationGroupMessage,
        alert_sound::AlertSound, pending_notifications::NotificationStatus,
    },
    quiet_schedule_group::{QuietScheduleGroup, QuietScheduleMessage},
    session_focus_group::{SessionFocusGroup, SessionFocusMessage},
    weather_group::WeatherMessage,
};

#[derive(Clone, Copy)]
pub struct AgendaMenuFromParent {
    pub status: NotificationStatus,
    pub alert_sound: AlertSound,
}

#[derive(Debug, Clone)]
pub enum AgendaMenuMessage {
    Clock(ClockMessage),
    Caldav(CaldavMessage),
    Weather(WeatherMessage),
    Location(LocationMessage),
    QuietSchedule(QuietScheduleMessage),
    Notification(NotificationGroupMessage),
    SessionFocus(SessionFocusMessage),
    Shared(NodeStateMessage),
}

impl AgendaMenu {
    pub fn load(&self, config: &Config, clock: Clock) -> Task<AgendaMenuMessage> {
        Task::batch([
            SessionFocusGroup::load(config, clock).map(AgendaMenuMessage::SessionFocus),
            QuietScheduleGroup::load().map(AgendaMenuMessage::QuietSchedule),
        ])
    }

    pub fn bus_subscription(&self, system_bus: &SystemBus) -> Subscription<AgendaMenuMessage> {
        Subscription::batch([
            QuietScheduleGroup::resume_subscription(system_bus)
                .map(AgendaMenuMessage::QuietSchedule),
            SessionFocusGroup::sleep_subscription(system_bus).map(AgendaMenuMessage::SessionFocus),
        ])
    }

    #[must_use]
    pub fn card(
        &self,
        location: &LatestSourceValue<LocationUpdateSource>,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
        status: NotificationStatus,
        alert_sound: AlertSound,
    ) -> Option<HoverCard> {
        let row = NodeName::Named(key.name.clone());
        match key.group.family {
            IndicatorGroupFamily::Clock => self.clock_group.card(config, clock, &row),
            IndicatorGroupFamily::Caldav => self.caldav_group.card(config, clock, &row),
            IndicatorGroupFamily::Weather => self.weather_group.card(location, config, clock, &row),
            IndicatorGroupFamily::Location => {
                self.location_group.card(location, config, clock, &row)
            }
            IndicatorGroupFamily::QuietSchedule => {
                self.quiet_schedule_group.card(config, clock, &row)
            }
            IndicatorGroupFamily::Notification => self.notification_group.card(
                &row,
                config,
                clock,
                status,
                alert_sound,
                &self.quiet_schedule_group,
            ),
            IndicatorGroupFamily::SessionFocus => {
                self.session_focus_group.card(config, clock, &row)
            }
            _ => None,
        }
    }
}

impl PanelNode for AgendaMenu {
    type Message = AgendaMenuMessage;
    type FromParent<'parent> = AgendaMenuFromParent;
    type ParentState<'parent> = &'parent LatestSourceValue<LocationUpdateSource>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        location: Self::ParentState<'node>,
    ) -> Element<'node, AgendaMenuMessage> {
        let groups_at = |place| {
            [
                self.clock_group
                    .view(config, clock, place, (), ())
                    .map(AgendaMenuMessage::Clock),
                self.caldav_group
                    .view(config, clock, place, (), ())
                    .map(AgendaMenuMessage::Caldav),
                self.weather_group
                    .view(config, clock, place, (), location)
                    .map(AgendaMenuMessage::Weather),
                self.location_group
                    .view(config, clock, place, (), location)
                    .map(AgendaMenuMessage::Location),
                self.quiet_schedule_group
                    .view(config, clock, place, (), ())
                    .map(AgendaMenuMessage::QuietSchedule),
                self.notification_group
                    .view(
                        config,
                        clock,
                        place,
                        NotificationFromParent {
                            status: from_parent.status,
                            alert_sound: from_parent.alert_sound,
                            quiet_schedule: &self.quiet_schedule_group,
                        },
                        (),
                    )
                    .map(AgendaMenuMessage::Notification),
                self.session_focus_group
                    .view(config, clock, place, (), ())
                    .map(AgendaMenuMessage::SessionFocus),
            ]
        };
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => {
                Column::with_children(groups_at(DrawPlacement::GroupRow(layout))).into()
            }
            DrawPlacement::PanelItem => row(groups_at(DrawPlacement::PanelItem))
                .align_y(Alignment::Center)
                .into(),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: AgendaMenuMessage,
        config: &Config,
        clock: Clock,
        location: Self::ParentState<'_>,
    ) -> NodeAction<AgendaMenuMessage> {
        match message {
            AgendaMenuMessage::Clock(message) => self
                .clock_group
                .update(message, config, clock, ())
                .map(AgendaMenuMessage::Clock),
            AgendaMenuMessage::Caldav(message) => self
                .caldav_group
                .update(message, config, clock, ())
                .map(AgendaMenuMessage::Caldav),
            AgendaMenuMessage::Weather(message) => self
                .weather_group
                .update(message, config, clock, location)
                .map(AgendaMenuMessage::Weather),
            AgendaMenuMessage::Location(message) => self
                .location_group
                .update(message, config, clock, location)
                .map(AgendaMenuMessage::Location),
            AgendaMenuMessage::QuietSchedule(message) => self
                .quiet_schedule_group
                .update(message, config, clock, ())
                .map(AgendaMenuMessage::QuietSchedule),
            AgendaMenuMessage::Notification(NotificationGroupMessage::DoNotDisturb(
                DoNotDisturbMessage::Pressed,
            )) => self
                .quiet_schedule_group
                .update(QuietScheduleMessage::ToggleQuietNow, config, clock, ())
                .map(AgendaMenuMessage::QuietSchedule),
            AgendaMenuMessage::Notification(message) => self
                .notification_group
                .update(message, config, clock, ())
                .map(AgendaMenuMessage::Notification),
            AgendaMenuMessage::SessionFocus(message) => self
                .session_focus_group
                .update(message, config, clock, ())
                .map(AgendaMenuMessage::SessionFocus),
            AgendaMenuMessage::Shared(shared) => {
                let restore = shared;
                NodeAction::Batch(vec![
                    self.update(
                        AgendaMenuMessage::Clock(ClockMessage::State(restore.clone())),
                        config,
                        clock,
                        location,
                    ),
                    self.update(
                        AgendaMenuMessage::Caldav(CaldavMessage::State(restore.clone())),
                        config,
                        clock,
                        location,
                    ),
                    self.update(
                        AgendaMenuMessage::Weather(WeatherMessage::State(restore.clone())),
                        config,
                        clock,
                        location,
                    ),
                    self.update(
                        AgendaMenuMessage::Location(LocationMessage::State(restore.clone())),
                        config,
                        clock,
                        location,
                    ),
                    self.update(
                        AgendaMenuMessage::QuietSchedule(QuietScheduleMessage::State(
                            restore.clone(),
                        )),
                        config,
                        clock,
                        location,
                    ),
                    self.update(
                        AgendaMenuMessage::Notification(NotificationGroupMessage::State(
                            restore.clone(),
                        )),
                        config,
                        clock,
                        location,
                    ),
                    self.update(
                        AgendaMenuMessage::SessionFocus(SessionFocusMessage::State(restore)),
                        config,
                        clock,
                        location,
                    ),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        location: Self::ParentState<'_>,
    ) -> Subscription<AgendaMenuMessage> {
        Subscription::batch([
            self.clock_group
                .subscription(config, ())
                .map(AgendaMenuMessage::Clock),
            self.caldav_group
                .subscription(config, ())
                .map(AgendaMenuMessage::Caldav),
            self.weather_group
                .subscription(config, location)
                .map(AgendaMenuMessage::Weather),
            self.location_group
                .subscription(config, location)
                .map(AgendaMenuMessage::Location),
            self.quiet_schedule_group
                .subscription(config, ())
                .map(AgendaMenuMessage::QuietSchedule),
            self.notification_group
                .subscription(config, ())
                .map(AgendaMenuMessage::Notification),
            self.session_focus_group
                .subscription(config, ())
                .map(AgendaMenuMessage::SessionFocus),
        ])
    }
}

impl AgendaMenu {
    pub fn cascade_groups<'node>(
        &'node self,
        location: &'node LatestSourceValue<LocationUpdateSource>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        status: NotificationStatus,
        alert_sound: AlertSound,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, AgendaMenuMessage>> {
        iter::once(
            CascadeGroup::with_rows_when_open(
                self.clock_group.state.key.clone(),
                self.clock_group
                    .view(config, clock, DrawPlacement::GroupRow(layout), (), ()),
                open_submenus,
                || self.clock_group.rows_view(config, clock, layout),
            )
            .map(AgendaMenuMessage::Clock),
        )
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.caldav_group.state.key.clone(),
                self.caldav_group
                    .view(config, clock, DrawPlacement::GroupRow(layout), (), ()),
                open_submenus,
                || self.caldav_group.rows_view(config, clock, layout),
            )
            .map(AgendaMenuMessage::Caldav),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.weather_group.state.key.clone(),
                self.weather_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    location,
                ),
                open_submenus,
                || {
                    self.weather_group
                        .rows_view(location, config, clock, layout)
                },
            )
            .map(AgendaMenuMessage::Weather),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.location_group.state.key.clone(),
                self.location_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    location,
                ),
                open_submenus,
                || {
                    self.location_group
                        .rows_view(location, config, clock, layout)
                },
            )
            .map(AgendaMenuMessage::Location),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.quiet_schedule_group.state.key.clone(),
                self.quiet_schedule_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || self.quiet_schedule_group.rows_view(config, clock, layout),
            )
            .map(AgendaMenuMessage::QuietSchedule),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.notification_group.state.key.clone(),
                self.notification_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    NotificationFromParent {
                        status,
                        alert_sound,
                        quiet_schedule: &self.quiet_schedule_group,
                    },
                    (),
                ),
                open_submenus,
                || {
                    self.notification_group.rows_view(
                        config,
                        clock,
                        NotificationFromParent {
                            status,
                            alert_sound,
                            quiet_schedule: &self.quiet_schedule_group,
                        },
                        layout,
                    )
                },
            )
            .map(AgendaMenuMessage::Notification),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.session_focus_group.state.key.clone(),
                self.session_focus_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || self.session_focus_group.rows_view(config, clock, layout),
            )
            .map(AgendaMenuMessage::SessionFocus),
        ))
        .collect()
    }
}
