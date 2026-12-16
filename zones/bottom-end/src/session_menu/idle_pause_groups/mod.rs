use std::sync::Arc;

use sottomano_panel_nodes::group_indicators::node_tree::BusLink;
use sottomano_system_readings::{Source, system_protocol_clients::dbus_desktop_buses::SystemBus};
mod chain_settings;
mod external_power_standby;
mod hibernate_delay;
mod idle_group_update;
mod idle_group_views;
mod idle_pause_group;
mod idle_timeline;
mod pause_blocker_indicators;
mod pause_group_elements;
mod sqlite_idle_delays;
mod stage_schedule_cards;
mod stage_timer_row;

use std::convert::identity;

use iced::{
    Task,
    futures::{StreamExt, stream},
    task,
};
use sottomano_panel_nodes::{
    group_indicators::slider_control::ControlMessage,
    idle_chain::{
        idle_notify_ladder::{
            ArmedIdleChain, IdleTimeout, performed_idle_action_edges,
            timer::{IdleTimer, TimerChange},
        },
        relative_idle_chain::StageSetting,
    },
    menu_update::ScreenOffOverride,
};
use sottomano_surfaces::{
    background_runtime::sqlite_singleton_flag, hover_cards::latest_source_value::LatestSourceValue,
};
use sottomano_system_readings::{
    login_session_presence::{
        compositor_idle_inhibition::CompositorIdleInhibition,
        focus_time_ledger::ScreenEdge,
        idle_session_actions::IdleAction,
        kernel_sleep_obstacles::{SleepObstacles, SleepState},
        screensaver_bus_idle_inhibitors::ScreenSaverInhibitors,
        system_hibernate_delay::HibernateDelay,
        wayland_idle_notify::IdleEdge,
    },
    systemd_units_journal::unit_active_state::UnitChangeFailure,
};

use self::{
    chain_settings::capability_availability,
    external_power_standby::ExternalPowerStandby,
    hibernate_delay::HibernateDelayApply,
    pause_blocker_indicators::{
        PauseBlocker, TimerArming, pause_title,
        sleep_obstacle_blockers::{
            ScreensaverFacts, pause_blockers_with_sleep_obstacles, screensaver_pause_blockers,
        },
    },
    pause_group_elements::stage_slider_glyph,
    stage_schedule_cards::stage_caption,
};
pub use self::{
    idle_pause_group::{IdlePauseGroups, IdlePauseMessage},
    sqlite_idle_delays::Timeouts,
};

pub struct IdlePause {
    pub timer: IdleTimer,
}

impl IdlePause {
    fn new(stage: IdleAction) -> Self {
        Self {
            timer: IdleTimer::new(pause_title(stage), stage_slider_glyph(stage)),
        }
    }
}

pub enum IdleWatch {
    Disarmed,
    Watching {
        armed_chain: ArmedIdleChain,
        _watcher: task::Handle,
    },
}

pub struct IdleChainState {
    pub lock: IdlePause,
    pub screen_off: IdlePause,
    pub sleep: IdlePause,
    pub hibernate: IdlePause,
    pub power_down: IdlePause,
    pub screen_off_override: ScreenOffOverride,
    pub external_power_standby: ExternalPowerStandby,
    pub idle_watch: IdleWatch,
    pub sleep_obstacles: LatestSourceValue<SleepObstacles>,
    pub idle_inhibitors: LatestSourceValue<ScreenSaverInhibitors>,
    pub idle_inhibition: LatestSourceValue<CompositorIdleInhibition>,
    pub hibernate_delay: LatestSourceValue<HibernateDelay>,
    pub hibernate_delay_apply: HibernateDelayApply,
    pub pause_blockers: Vec<PauseBlocker>,
}

impl Default for IdleChainState {
    fn default() -> Self {
        Self {
            lock: IdlePause::new(IdleAction::Lock),
            screen_off: IdlePause::new(IdleAction::ScreenOff),
            sleep: IdlePause::new(IdleAction::Sleep),
            hibernate: IdlePause::new(IdleAction::Hibernate),
            power_down: IdlePause::new(IdleAction::PowerOff),
            screen_off_override: ScreenOffOverride::FollowsSlider,
            external_power_standby: ExternalPowerStandby::Skipped,
            idle_watch: IdleWatch::Disarmed,
            sleep_obstacles: LatestSourceValue::default(),
            idle_inhibitors: LatestSourceValue::default(),
            idle_inhibition: LatestSourceValue::default(),
            hibernate_delay: LatestSourceValue::default(),
            hibernate_delay_apply: HibernateDelayApply::Settled,
            pause_blockers: Vec::new(),
        }
    }
}

impl IdleChainState {
    pub fn load() -> Task<IdlePauseMessage> {
        Task::batch([
            Task::perform(sqlite_idle_delays::load(), IdlePauseMessage::Loaded),
            Task::perform(
                sqlite_singleton_flag::load(ExternalPowerStandby::Skipped),
                IdlePauseMessage::ExternalPowerStandbyLoaded,
            ),
        ])
    }

    fn pause_mut(&mut self, kind: IdleAction) -> &mut IdlePause {
        match kind {
            IdleAction::Lock => &mut self.lock,
            IdleAction::ScreenOff => &mut self.screen_off,
            IdleAction::Sleep => &mut self.sleep,
            IdleAction::Hibernate => &mut self.hibernate,
            IdleAction::PowerOff => &mut self.power_down,
        }
    }

    #[must_use]
    pub fn pause(&self, kind: IdleAction) -> &IdlePause {
        match kind {
            IdleAction::Lock => &self.lock,
            IdleAction::ScreenOff => &self.screen_off,
            IdleAction::Sleep => &self.sleep,
            IdleAction::Hibernate => &self.hibernate,
            IdleAction::PowerOff => &self.power_down,
        }
    }

    pub fn close_all_timers(&mut self) {
        IdleAction::ALL
            .into_iter()
            .for_each(|kind| self.pause_mut(kind).timer.close());
    }

    fn close_others(&mut self, kept: IdleAction) {
        IdleAction::ALL
            .into_iter()
            .filter(|kind| *kind != kept)
            .for_each(|kind| self.pause_mut(kind).timer.close());
    }

    pub fn receive_timeouts(&mut self, timeouts: &Timeouts) -> Task<IdlePauseMessage> {
        IdleAction::ALL.into_iter().for_each(|kind| {
            self.pause_mut(kind)
                .timer
                .set_timeout(timeouts.timeout_for(kind));
        });
        self.rearm()
    }

    pub fn receive_standby_choice(
        &mut self,
        saved_choice: ExternalPowerStandby,
    ) -> Task<IdlePauseMessage> {
        self.external_power_standby = saved_choice;
        self.rearm()
    }

    pub fn receive_sleep_obstacles(
        &mut self,
        delivery: Result<Arc<SleepObstacles>, <SleepObstacles as Source>::SourceError>,
    ) -> Task<IdlePauseMessage> {
        self.sleep_obstacles.receive_pushed(delivery);
        let hibernate_capability = self
            .sleep_obstacles
            .get()
            .map(|obstacles| obstacles.sleep_state_capability(SleepState::Hibernate));
        self.hibernate
            .timer
            .set_availability(capability_availability(hibernate_capability));
        self.rearm()
    }

    pub fn receive_idle_inhibitors(
        &mut self,
        delivery: Result<
            Arc<ScreenSaverInhibitors>,
            <ScreenSaverInhibitors as Source>::SourceError,
        >,
    ) {
        self.idle_inhibitors.receive_pushed(delivery);
        self.refresh_pause_blockers();
    }

    pub fn receive_idle_inhibition(
        &mut self,
        delivery: Result<
            Arc<CompositorIdleInhibition>,
            <CompositorIdleInhibition as Source>::SourceError,
        >,
    ) {
        self.idle_inhibition.receive_pushed(delivery);
        self.refresh_pause_blockers();
    }

    pub fn receive_hibernate_delay_outcome(&mut self, outcome: Result<(), UnitChangeFailure>) {
        self.hibernate_delay_apply = match outcome {
            Ok(()) => HibernateDelayApply::Settled,
            Err(failure) => HibernateDelayApply::Failed(failure.to_string()),
        };
    }

    pub fn update_timer(
        &mut self,
        system_bus: &BusLink<SystemBus>,
        kind: IdleAction,
        control_message: ControlMessage,
    ) -> Task<IdlePauseMessage> {
        match self.pause_mut(kind).timer.update(control_message) {
            TimerChange::None => Task::none(),
            TimerChange::Opened => {
                self.close_others(kind);
                Task::none()
            }
            TimerChange::Persist(value) => {
                let persist = Task::future(sqlite_idle_delays::save(self.timeouts())).map(
                    move |store_outcome| {
                        IdlePauseMessage::TimeoutPersisted(
                            kind,
                            ControlMessage::persisted(value, store_outcome),
                        )
                    },
                );
                Task::batch([
                    persist,
                    self.rearm(),
                    self.apply_wanted_hibernate_delay(system_bus),
                ])
            }
        }
    }

    fn refresh_pause_blockers(&mut self) {
        let armed_chain = self.idle_chain().armed();
        let screensaver_facts = ScreensaverFacts {
            idle_inhibitors: self
                .idle_inhibitors
                .get()
                .map_or(&[], |held| held.inhibitors.as_slice()),
            armed_triggers: &armed_chain.triggers,
            idle_inhibition: &self.idle_inhibition,
        };
        self.pause_blockers = match self.sleep_obstacles.get() {
            Some(obstacles) => pause_blockers_with_sleep_obstacles(
                obstacles,
                match self.hibernate.timer.setting() {
                    StageSetting::After(_) => TimerArming::Armed,
                    StageSetting::Off | StageSetting::Unavailable => TimerArming::Unarmed,
                },
                &screensaver_facts,
            ),
            None => screensaver_pause_blockers(&screensaver_facts),
        };
    }

    #[must_use]
    pub fn timeouts(&self) -> Timeouts {
        IdleAction::ALL
            .into_iter()
            .filter_map(|action| match self.pause(action).timer.timeout {
                IdleTimeout::After(timeout) => Some((action, timeout)),
                IdleTimeout::Never => None,
            })
            .collect()
    }

    pub fn pause_blockers_for(&self, pause: IdleAction) -> impl Iterator<Item = &PauseBlocker> {
        self.pause_blockers
            .iter()
            .filter(move |blocker| blocker.pause == pause)
    }

    pub(super) fn override_screen_off(
        &mut self,
        screen_off_override: ScreenOffOverride,
    ) -> Task<IdlePauseMessage> {
        tracing::debug!(screen_off_override = ?screen_off_override, "screen off override received");
        self.screen_off_override = screen_off_override;
        self.rearm()
    }

    fn caption_sliders(&mut self) {
        let chain = self.idle_chain();
        IdleAction::ALL.into_iter().for_each(|stage| {
            self.pause_mut(stage)
                .timer
                .caption_after(stage_caption(stage, chain.stage(stage)));
        });
    }

    fn rearm(&mut self) -> Task<IdlePauseMessage> {
        self.caption_sliders();
        self.refresh_pause_blockers();
        let armed_chain = self.idle_chain().armed();
        if let IdleWatch::Watching {
            armed_chain: watched_chain,
            ..
        } = &self.idle_watch
            && *watched_chain == armed_chain
        {
            tracing::debug!(triggers = ?armed_chain.triggers, "idle watcher kept");
            return Task::none();
        }
        if armed_chain.triggers.is_empty() {
            tracing::debug!("idle watcher disarmed");
            self.idle_watch = IdleWatch::Disarmed;
            return Task::none();
        }
        tracing::debug!(triggers = ?armed_chain.triggers, "idle watcher replaced");
        let performing_chain = armed_chain.clone();
        let idle_action_messages =
            performed_idle_action_edges(armed_chain.clone()).flat_map(move |tagged| {
                tracing::debug!(stage = ?tagged.tag, edge = ?tagged.edge, "idle edge");
                let due_action = (tagged.edge == IdleEdge::Idled).then(|| {
                    IdlePauseMessage::IdleActionDue(performing_chain.performed_action(tagged.tag))
                });
                let screen_power = (tagged.tag == IdleAction::ScreenOff).then_some(
                    IdlePauseMessage::ScreenPowerChangedByIdleAction(match tagged.edge {
                        IdleEdge::Idled => ScreenEdge::Off,
                        IdleEdge::Resumed => ScreenEdge::On,
                    }),
                );
                stream::iter(due_action.into_iter().chain(screen_power))
            });
        let (watcher, handle) = Task::run(idle_action_messages, identity).abortable();
        self.idle_watch = IdleWatch::Watching {
            armed_chain,
            _watcher: handle.abort_on_drop(),
        };
        watcher
    }
}
