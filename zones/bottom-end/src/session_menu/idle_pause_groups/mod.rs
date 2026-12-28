use sottomano_panel_nodes::group_indicators::node_tree::BusLink;
use sottomano_system_readings::{
    Source,
    login_session_presence::{
        compositor_idle_inhibition::CompositorIdleInhibitionSource,
        kernel_sleep_obstacles::SleepObstaclesSource,
        screensaver_bus_idle_inhibitors::ScreenSaverInhibitorsSource,
        system_hibernate_delay::HibernateDelaySource,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
mod chain_settings;
mod external_power_standby;
mod hibernate_delay;
pub mod idle_chain_control;
mod idle_pause_group;
mod idle_timeline;
mod pause_blocker_indicators;
mod pause_group_elements;
mod sqlite_idle_delays;
mod stage_schedule_cards;
mod stage_sections;
mod stage_timer;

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
            timer::{ActionAvailability, IdleTimer, TimerChange},
        },
        relative_idle_chain::StageSetting,
    },
    menu_update::ScreenOffOverride,
    setting_indicators::controlled_setting,
};
use sottomano_surfaces::{
    background_runtime::{clock::Clock, sqlite_singleton_flag},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_keys::idle_pause_indicators::IdlePauseIndicatorKey,
};
use sottomano_system_readings::{
    login_session_presence::{
        compositor_idle_inhibition::CompositorIdleInhibition,
        focus_time_ledger::ScreenEdge,
        idle_session_actions::{IdleAction, IdleStages, StagedValue},
        kernel_sleep_obstacles::{SleepObstacles, SleepState},
        screensaver_bus_idle_inhibitors::ScreenSaverInhibitors,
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
    pub pauses: IdleStages<IdlePause>,
    pub screen_off_override: ScreenOffOverride,
    pub external_power_standby: ExternalPowerStandby,
    pub idle_watch: IdleWatch,
    pub sleep_obstacles: LatestSourceValue<SleepObstaclesSource>,
    pub idle_inhibitors: LatestSourceValue<ScreenSaverInhibitorsSource>,
    pub idle_inhibition: LatestSourceValue<CompositorIdleInhibitionSource>,
    pub hibernate_delay: LatestSourceValue<HibernateDelaySource>,
    pub hibernate_delay_apply: HibernateDelayApply,
    pub pause_blockers: Vec<PauseBlocker>,
}

impl Default for IdleChainState {
    fn default() -> Self {
        Self {
            pauses: IdleStages::per_stage(IdlePause::new),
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

    pub fn close_all_timers(&mut self) {
        self.pauses
            .iter_mut()
            .for_each(|StagedValue { value: pause, .. }| pause.timer.close());
    }

    fn close_others(&mut self, kept: IdleAction) {
        self.pauses
            .iter_mut()
            .filter(|StagedValue { stage, .. }| *stage != kept)
            .for_each(|StagedValue { value: pause, .. }| pause.timer.close());
    }

    pub fn receive_timeouts(&mut self, timeouts: &Timeouts) -> Task<IdlePauseMessage> {
        self.pauses.iter_mut().for_each(
            |StagedValue {
                 stage,
                 value: pause,
             }| {
                pause.timer.set_timeout(timeouts.timeout_for(stage));
            },
        );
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
        delivery: Result<SleepObstacles, <SleepObstaclesSource as Source>::SourceError>,
        clock: Clock,
    ) -> Task<IdlePauseMessage> {
        self.sleep_obstacles.receive(delivery, clock);
        let hibernate_availability =
            self.sleep_obstacles
                .get()
                .map_or(ActionAvailability::Available, |obstacles| {
                    capability_availability(obstacles.sleep_state_capability(SleepState::Hibernate))
                });
        self.pauses
            .hibernate
            .timer
            .set_availability(hibernate_availability);
        self.rearm()
    }

    pub fn receive_idle_inhibitors(
        &mut self,
        delivery: Result<
            ScreenSaverInhibitors,
            <ScreenSaverInhibitorsSource as Source>::SourceError,
        >,
        clock: Clock,
    ) {
        self.idle_inhibitors.receive(delivery, clock);
        self.refresh_pause_blockers();
    }

    pub fn receive_idle_inhibition(
        &mut self,
        delivery: Result<
            CompositorIdleInhibition,
            <CompositorIdleInhibitionSource as Source>::SourceError,
        >,
        clock: Clock,
    ) {
        self.idle_inhibition.receive(delivery, clock);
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
        match self.pauses[kind].timer.update(control_message) {
            TimerChange::None => Task::none(),
            TimerChange::Opened => {
                self.close_others(kind);
                Task::none()
            }
            TimerChange::Persist(value) => {
                let persist = Task::future(sqlite_idle_delays::save(self.timeouts())).map(
                    move |store_outcome| {
                        IdlePauseMessage::Indicator(controlled_setting(
                            IdlePauseIndicatorKey::from(kind),
                            ControlMessage::persisted(value, store_outcome),
                        ))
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
                match self.pauses.hibernate.timer.setting() {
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
        self.pauses
            .iter()
            .filter_map(
                |StagedValue {
                     stage,
                     value: pause,
                 }| match pause.timer.timeout {
                    IdleTimeout::After(timeout) => Some((stage, timeout)),
                    IdleTimeout::Never => None,
                },
            )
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
        self.pauses.iter_mut().for_each(
            |StagedValue {
                 stage,
                 value: pause,
             }| {
                pause
                    .timer
                    .caption_after(stage_caption(stage, chain.stages[stage]));
            },
        );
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
