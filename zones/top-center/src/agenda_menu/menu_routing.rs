use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription, Task,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, CascadeGroup, ChildEvent, DrawPlacement, KeyedChildEvent, Liveness, NodeAction,
    NodeStateMessage, PanelNode, change_groups, panel_node::PanelNode as IndexedNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    menu_handles::{menu_group_keys::AgendaGroupKey, node_key::NodeKey},
};
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::SystemBus;
use sottomano_toml_config::Config;

use super::{
    AgendaInput, AgendaMenu, AgendaParentState,
    caldav_group::CaldavMessage,
    clock_group::ClockMessage,
    location_group::LocationMessage,
    notification_group::{NotificationGroupMessage, NotificationIndicatorMessage},
    quiet_schedule_group::{QuietScheduleMessage, quiet_schedule_control::QuietScheduleControl},
    session_focus_group::{FocusIndicatorMessage, SessionFocusMessage, SessionFocusState},
    weather_group::WeatherMessage,
};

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

impl AgendaMenu {
    pub fn load(config: &Config, clock: Clock) -> Task<AgendaMenuMessage> {
        Task::batch([
            SessionFocusState::load(config, clock).map(AgendaMenuMessage::SessionFocus),
            QuietScheduleControl::load().map(AgendaMenuMessage::QuietSchedule),
        ])
    }

    pub fn bus_subscription(system_bus: &SystemBus) -> Subscription<AgendaMenuMessage> {
        Subscription::batch([
            QuietScheduleControl::resume_subscription(system_bus)
                .map(AgendaMenuMessage::QuietSchedule),
            SessionFocusState::sleep_subscription(system_bus).map(AgendaMenuMessage::SessionFocus),
        ])
    }

    #[must_use]
    pub const fn input<'menu>(
        &'menu self,
        parent_state: AgendaParentState<'menu>,
        config: &'menu Config,
    ) -> AgendaInput<'menu> {
        parent_state.menu_input(&self.quiet_schedule, &self.session_focus, config)
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        parent_state: AgendaParentState<'node>,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, AgendaMenuMessage>> {
        self.group_cascades(
            self.input(parent_state, config),
            config,
            clock,
            layout,
            open_submenus,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
        parent_state: AgendaParentState<'_>,
    ) -> Option<HoverCard> {
        match self.group_card(key, self.input(parent_state, config), config, clock) {
            CardOffer::Card(hover_card) => Some(hover_card),
            CardOffer::NoCard => None,
        }
    }

    fn group_update(
        &mut self,
        key: AgendaGroupKey,
        message: AgendaMenuMessage,
        parent_state: AgendaParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<AgendaMenuMessage> {
        let input = parent_state.menu_input(&self.quiet_schedule, &self.session_focus, config);
        match self.groups.get_mut(&key) {
            Some(group) => group.update(key, message, input, config, clock),
            None => NodeAction::None,
        }
    }

    fn reading_changed(
        &mut self,
        key: AgendaGroupKey,
        parent_state: AgendaParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<AgendaMenuMessage> {
        let input = parent_state.menu_input(&self.quiet_schedule, &self.session_focus, config);
        match self.groups.get_mut(&key) {
            Some(group) => group.menu_reading_changed(key, input, config, clock),
            None => NodeAction::None,
        }
    }

    fn quiet_schedule_updated(
        &mut self,
        message: QuietScheduleMessage,
        clock: Clock,
    ) -> NodeAction<AgendaMenuMessage> {
        if self[AgendaGroupKey::QuietSchedule].menu_reading_liveness() != Liveness::Open {
            self.quiet_schedule.close_sliders();
        }
        self.quiet_schedule
            .update(message, clock)
            .map(AgendaMenuMessage::QuietSchedule)
    }

    fn quiet_schedule_changed(
        &mut self,
        message: QuietScheduleMessage,
        parent_state: AgendaParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<AgendaMenuMessage> {
        match message {
            message @ (QuietScheduleMessage::State(_)
            | QuietScheduleMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::State(_),
                ..
            })) => {
                let updated = self.group_update(
                    AgendaGroupKey::QuietSchedule,
                    AgendaMenuMessage::QuietSchedule(message.clone()),
                    parent_state,
                    config,
                    clock,
                );
                let scheduled = self.quiet_schedule_updated(message, clock);
                NodeAction::Batch(vec![updated, scheduled])
            }
            message => self
                .quiet_schedule
                .update(message, clock)
                .map(AgendaMenuMessage::QuietSchedule),
        }
    }

    fn session_focus_changed(
        &mut self,
        message: SessionFocusMessage,
        parent_state: AgendaParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<AgendaMenuMessage> {
        let focus_config = &config.panel_menus.agenda.focus_session;
        match message {
            SessionFocusMessage::Tracker(message) => {
                let span_writes = self
                    .session_focus
                    .track(message, focus_config, clock)
                    .map(AgendaMenuMessage::SessionFocus);
                NodeAction::Batch(vec![
                    span_writes.into(),
                    self.reading_changed(AgendaGroupKey::SessionFocus, parent_state, config, clock),
                ])
            }
            SessionFocusMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(FocusIndicatorMessage::WarningSnoozed),
                ..
            }) => {
                self.session_focus.snooze_warning(focus_config, clock);
                self.reading_changed(AgendaGroupKey::SessionFocus, parent_state, config, clock)
            }
            message => self.group_update(
                AgendaGroupKey::SessionFocus,
                AgendaMenuMessage::SessionFocus(message),
                parent_state,
                config,
                clock,
            ),
        }
    }
}

impl PanelNode for AgendaMenu {
    type Message = AgendaMenuMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = AgendaParentState<'parent>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        (): (),
        parent_state: AgendaParentState<'node>,
    ) -> Element<'node, AgendaMenuMessage> {
        let input = self.input(parent_state, config);
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => {
                Column::with_children(self.group_views(
                    input,
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                ))
                .into()
            }
            DrawPlacement::PanelItem => {
                Row::with_children(self.group_views(input, config, clock, placement))
                    .align_y(Alignment::Center)
                    .into()
            }
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: AgendaMenuMessage,
        config: &Config,
        clock: Clock,
        parent_state: AgendaParentState<'_>,
    ) -> NodeAction<AgendaMenuMessage> {
        let key = match &message {
            AgendaMenuMessage::Clock(_) => AgendaGroupKey::Clock,
            AgendaMenuMessage::Caldav(_) => AgendaGroupKey::Caldav,
            AgendaMenuMessage::Weather(_) => AgendaGroupKey::Weather,
            AgendaMenuMessage::Location(_) => AgendaGroupKey::Location,
            AgendaMenuMessage::Notification(NotificationGroupMessage::Indicator(
                KeyedChildEvent {
                    event: ChildEvent::Node(NotificationIndicatorMessage::DoNotDisturbPressed),
                    ..
                },
            )) => {
                return self
                    .quiet_schedule
                    .update(QuietScheduleMessage::ToggleQuietNow, clock)
                    .map(AgendaMenuMessage::QuietSchedule);
            }
            AgendaMenuMessage::Notification(_) => AgendaGroupKey::Notification,
            AgendaMenuMessage::LocationRenewed => {
                return self.reading_changed(AgendaGroupKey::Location, parent_state, config, clock);
            }
            AgendaMenuMessage::QuietSchedule(message) => {
                return self.quiet_schedule_changed(message.clone(), parent_state, config, clock);
            }
            AgendaMenuMessage::SessionFocus(message) => {
                return self.session_focus_changed(message.clone(), parent_state, config, clock);
            }
            AgendaMenuMessage::Shared(shared) => {
                let input =
                    parent_state.menu_input(&self.quiet_schedule, &self.session_focus, config);
                let changed = change_groups(&mut self.groups, |key, group| {
                    group.state_changed(key, shared.clone(), input, config, clock)
                });
                let scheduled =
                    self.quiet_schedule_updated(QuietScheduleMessage::State(shared.clone()), clock);
                return NodeAction::Batch(vec![changed, scheduled]);
            }
        };
        self.group_update(key, message, parent_state, config, clock)
    }

    fn subscription(
        &self,
        config: &Config,
        parent_state: AgendaParentState<'_>,
    ) -> Subscription<AgendaMenuMessage> {
        Subscription::batch([
            SessionFocusState::idle_subscription(config).map(AgendaMenuMessage::SessionFocus),
            self.group_subscriptions(self.input(parent_state, config), config),
        ])
    }
}
