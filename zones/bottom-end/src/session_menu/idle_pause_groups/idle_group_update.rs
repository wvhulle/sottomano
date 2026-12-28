use iced::Subscription;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{ChildEvent, KeyedChildEvent, NodeAction, NodeOpening},
    setting_indicators::SettingMessage,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    indicator_keys::idle_pause_indicators::IdlePauseIndicatorKey,
};
use sottomano_system_readings::login_session_presence::{
    compositor_idle_inhibition::CompositorIdleInhibitionSource, idle_session_actions::IdleAction,
    kernel_sleep_obstacles::SleepObstaclesSource,
    screensaver_bus_idle_inhibitors::ScreenSaverInhibitorsSource,
    system_hibernate_delay::HibernateDelaySource,
};
use sottomano_toml_config::Config;

use super::{IdlePauseGroups, IdlePauseMessage};

impl IdlePauseGroups {
    fn change_setting(
        &mut self,
        key: IdlePauseIndicatorKey,
        message: SettingMessage,
    ) -> NodeAction<IdlePauseMessage> {
        let stage = match key {
            IdlePauseIndicatorKey::Lock => IdleAction::Lock,
            IdlePauseIndicatorKey::ScreenOff => IdleAction::ScreenOff,
            IdlePauseIndicatorKey::Standby => IdleAction::Sleep,
            IdlePauseIndicatorKey::Hibernate => IdleAction::Hibernate,
            IdlePauseIndicatorKey::PowerDown => IdleAction::PowerOff,
            IdlePauseIndicatorKey::StandbyOnMains => {
                return match message {
                    SettingMessage::Pressed => {
                        self.chain_state.toggle_external_power_standby().into()
                    }
                    SettingMessage::ResetToTheme | SettingMessage::Controlled(_) => {
                        NodeAction::None
                    }
                };
            }
            IdlePauseIndicatorKey::Timeline
            | IdlePauseIndicatorKey::SystemHibernateDelay
            | IdlePauseIndicatorKey::HibernateDelayFailure
            | IdlePauseIndicatorKey::ScheduledShutdown => return NodeAction::None,
        };
        match message {
            SettingMessage::Controlled(control_message) => self
                .chain_state
                .update_timer(&self.system_bus, stage, control_message)
                .into(),
            SettingMessage::Pressed | SettingMessage::ResetToTheme => NodeAction::None,
        }
    }

    pub fn update(
        &mut self,
        message: IdlePauseMessage,
        config: &Config,
        clock: Clock,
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
                let rearmed = self.chain_state.receive_sleep_obstacles(*delivery, clock);
                NodeAction::Batch(vec![
                    rearmed.into(),
                    self.indicators.reading_changed(
                        IdlePauseIndicatorKey::ScheduledShutdown,
                        &self.chain_state,
                        &self.state,
                        config,
                        clock,
                    ),
                ])
            }
            IdlePauseMessage::IdleInhibitors(delivery) => {
                self.chain_state.receive_idle_inhibitors(*delivery, clock);
                NodeAction::None
            }
            IdlePauseMessage::IdleInhibition(delivery) => {
                self.chain_state.receive_idle_inhibition(*delivery, clock);
                NodeAction::None
            }
            IdlePauseMessage::HibernateDelay(delivery) => {
                self.chain_state.hibernate_delay.receive(*delivery, clock);
                NodeAction::None
            }
            IdlePauseMessage::HibernateDelayApplied(outcome) => {
                self.chain_state.receive_hibernate_delay_outcome(outcome);
                NodeAction::None
            }
            IdlePauseMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(message) => self.change_setting(key, message),
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            IdlePauseMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.session_bus.adopt(&message);
                let changed = self.indicators.state_changed(message, &mut self.state);
                if self.state.opening() == NodeOpening::Closed {
                    self.chain_state.close_all_timers();
                }
                changed
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<IdlePauseMessage> {
        Subscription::batch([
            self.system_bus
                .subscription(|bus| {
                    source_subscription(SleepObstaclesSource {
                        system_bus: bus,
                        idle_onset_after: config
                            .panel_menus
                            .agenda
                            .focus_session
                            .idle_detection_delay,
                        window_pids: self.compositor_window_pids.clone(),
                    })
                })
                .map(|delivery| IdlePauseMessage::SleepObstacles(Box::new(delivery))),
            self.session_bus
                .subscription(|session_bus| {
                    source_subscription(ScreenSaverInhibitorsSource { session_bus })
                })
                .map(|delivery| IdlePauseMessage::IdleInhibitors(Box::new(delivery))),
            source_subscription(HibernateDelaySource)
                .map(|delivery| IdlePauseMessage::HibernateDelay(Box::new(delivery))),
            source_subscription(CompositorIdleInhibitionSource {
                observed_after: config.panel_menus.agenda.focus_session.idle_detection_delay,
            })
            .map(|delivery| IdlePauseMessage::IdleInhibition(Box::new(delivery))),
        ])
    }
}
