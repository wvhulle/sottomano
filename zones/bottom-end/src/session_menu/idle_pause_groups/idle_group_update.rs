use corredo::popovers::{MenuRow, MenuRowContent, MenuRowEmphasis};
use iced::{Alignment, Element, Subscription, widget::Row};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        DrawPlacement, NodeAction, NodeOpening, NodeStateMessage, PanelItem, PanelNode, PinState,
    },
    row_selection::RowSelection,
};
use sottomano_surfaces::{
    background_runtime::{background_work::pushed_subscription, clock::Clock},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    login_session_presence::{
        compositor_idle_inhibition::CompositorIdleInhibition,
        idle_session_actions::StagedValue,
        kernel_sleep_obstacles::{SleepObstacleWatch, SleepObstacles},
        screensaver_bus_idle_inhibitors::ScreenSaverInhibitors,
        system_hibernate_delay::HibernateDelay,
    },
    system_protocol_clients::dbus_desktop_buses::OnBus,
};
use sottomano_toml_config::Config;

use super::{
    IdlePauseGroups, IdlePauseMessage, external_power_standby::StandbyMessage,
    stage_timer_row::StageTimerMessage,
};

impl IdlePauseGroups {
    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<IdlePauseMessage> {
        let timer_actions: Vec<NodeAction<IdlePauseMessage>> = self
            .timer_rows
            .iter_mut()
            .map(
                |StagedValue {
                     stage,
                     value: timer_row,
                 }| {
                    timer_row
                        .update(
                            StageTimerMessage::State(message.clone()),
                            config,
                            clock,
                            &self.state,
                        )
                        .map(move |row_message| IdlePauseMessage::StageTimer(stage, row_message))
                },
            )
            .collect();
        NodeAction::Batch(
            [
                self.timeline
                    .update(message.clone(), config, clock, &self.state)
                    .map(IdlePauseMessage::Timeline),
                self.standby
                    .update(
                        StandbyMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(IdlePauseMessage::Standby),
                self.system_hibernate_delay
                    .update(message.clone(), config, clock, &self.state)
                    .map(IdlePauseMessage::SystemHibernateDelay),
                self.hibernate_delay_failure
                    .update(message.clone(), config, clock, &self.state)
                    .map(IdlePauseMessage::HibernateDelayFailure),
                self.scheduled_shutdown
                    .update(message.clone(), config, clock, &self.state)
                    .map(IdlePauseMessage::ScheduledShutdown),
            ]
            .into_iter()
            .chain(timer_actions)
            .collect(),
        )
    }
}

impl PanelNode for IdlePauseGroups {
    type Message = IdlePauseMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, IdlePauseMessage> {
        let look = self.chain_state.headline_state();
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |engagement| self.icon_view(config, look.engaged_as(engagement)))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let headline = (self.state.pin == PinState::Pinned).then(|| {
                    PanelItem::new(self.icon_view(config, look)).group_view(&self.state, config)
                });
                Row::with_children(headline.into_iter().chain(self.placed_rows(
                    config,
                    clock,
                    placement,
                    RowSelection::Pinned,
                    |_row_state, element| element,
                )))
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(engagement) => {
                self.icon_view(config, look.engaged_as(engagement))
            }
        }
    }

    fn update(
        &mut self,
        message: IdlePauseMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<IdlePauseMessage> {
        match message {
            IdlePauseMessage::Loaded(timeouts) => {
                let rearmed = self.chain_state.receive_timeouts(&timeouts);
                rearmed.into()
            }
            IdlePauseMessage::ExternalPowerStandbyLoaded(saved_choice) => {
                let rearmed = self.chain_state.receive_standby_choice(saved_choice);
                rearmed.into()
            }
            IdlePauseMessage::ScreenPowerChangedByIdleAction(_) => NodeAction::None,
            IdlePauseMessage::CompositorWindowPids(window_pids) => {
                self.compositor_window_pids = window_pids;
                NodeAction::None
            }
            IdlePauseMessage::IdleActionDue(session_action) => {
                tracing::debug!(session_action = ?session_action, "idle action due");
                session_action.into()
            }
            IdlePauseMessage::ScreenOffOverridden(screen_off_override) => {
                let rearmed = self.chain_state.override_screen_off(screen_off_override);
                rearmed.into()
            }
            IdlePauseMessage::SleepObstacles(delivery) => {
                let rearmed = self.chain_state.receive_sleep_obstacles(*delivery);
                rearmed.into()
            }
            IdlePauseMessage::IdleInhibitors(delivery) => {
                self.chain_state.receive_idle_inhibitors(*delivery);
                NodeAction::None
            }
            IdlePauseMessage::IdleInhibition(delivery) => {
                self.chain_state.receive_idle_inhibition(*delivery);
                NodeAction::None
            }
            IdlePauseMessage::HibernateDelay(delivery) => {
                self.chain_state.hibernate_delay.receive_pushed(*delivery);
                NodeAction::None
            }
            IdlePauseMessage::HibernateDelayApplied(outcome) => {
                self.chain_state.receive_hibernate_delay_outcome(outcome);
                NodeAction::None
            }
            IdlePauseMessage::TimeoutPersisted(stage, control_message)
            | IdlePauseMessage::StageTimer(stage, StageTimerMessage::Control(control_message)) => {
                let changed =
                    self.chain_state
                        .update_timer(&self.system_bus, stage, control_message);
                changed.into()
            }
            IdlePauseMessage::StageTimer(stage, row_message) => self.timer_rows[stage]
                .update(row_message, config, clock, &self.state)
                .map(move |row_message| IdlePauseMessage::StageTimer(stage, row_message)),
            IdlePauseMessage::Standby(StandbyMessage::Toggle) => {
                let toggled = self.chain_state.toggle_external_power_standby();
                toggled.into()
            }
            IdlePauseMessage::Standby(row_message) => self
                .standby
                .update(row_message, config, clock, &self.state)
                .map(IdlePauseMessage::Standby),
            IdlePauseMessage::Timeline(row_message) => self
                .timeline
                .update(row_message, config, clock, &self.state)
                .map(IdlePauseMessage::Timeline),
            IdlePauseMessage::SystemHibernateDelay(row_message) => self
                .system_hibernate_delay
                .update(row_message, config, clock, &self.state)
                .map(IdlePauseMessage::SystemHibernateDelay),
            IdlePauseMessage::HibernateDelayFailure(row_message) => self
                .hibernate_delay_failure
                .update(row_message, config, clock, &self.state)
                .map(IdlePauseMessage::HibernateDelayFailure),
            IdlePauseMessage::ScheduledShutdown(row_message) => self
                .scheduled_shutdown
                .update(row_message, config, clock, &self.state)
                .map(IdlePauseMessage::ScheduledShutdown),
            IdlePauseMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.system_bus.adopt(&message);
                self.session_bus.adopt(&message);

                self.stored.update(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            IdlePauseMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.session_bus.adopt(&message);

                let changed = self.state.update(message);
                if self.state.opening() == NodeOpening::Closed {
                    self.chain_state.close_all_timers();
                }
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<IdlePauseMessage> {
        Subscription::batch([
            self.system_bus
                .subscription(|bus| {
                    let subscription_key = SleepObstacleWatch {
                        idle_onset_after: config
                            .panel_menus
                            .agenda
                            .session_focus
                            .idle_detection_delay,
                        window_pids: self.compositor_window_pids.clone(),
                    };
                    let inputs = subscription_key.clone();
                    pushed_subscription::<SleepObstacles>(OnBus { bus, inputs })
                        .with(subscription_key)
                })
                .map(|(_, delivery)| IdlePauseMessage::SleepObstacles(Box::new(delivery))),
            self.session_bus
                .subscription(pushed_subscription::<ScreenSaverInhibitors>)
                .map(|delivery| IdlePauseMessage::IdleInhibitors(Box::new(delivery))),
            pushed_subscription::<HibernateDelay>(())
                .map(|delivery| IdlePauseMessage::HibernateDelay(Box::new(delivery))),
            pushed_subscription::<CompositorIdleInhibition>(
                config.panel_menus.agenda.session_focus.idle_detection_delay,
            )
            .map(|delivery| IdlePauseMessage::IdleInhibition(Box::new(delivery))),
        ])
    }
}
