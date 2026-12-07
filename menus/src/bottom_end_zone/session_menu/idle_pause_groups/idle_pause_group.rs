use iced::{Element, Task};
use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    login_session_presence::{
        focus_time_ledger::ScreenEdge, idle_session_actions::IdleAction,
        kernel_sleep_obstacles::SleepObstacles,
        screensaver_bus_idle_inhibitors::ScreenSaverInhibitors,
        system_hibernate_delay::HibernateDelay,
    },
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
    systemd_units_journal::unit_active_state::UnitChangeFailure,
};
use sottomano_toml_config::Config;

use super::{
    IdleReadings, ScreenOffOverride, Timeouts,
    external_power_standby::{
        ExternalPowerStandby, STANDBY_ON_MAINS_NAME, StandbyMessage, StandbyRow,
    },
    hibernate_delay::{
        HIBERNATE_DELAY_FAILURE_NAME, HibernateDelayFailureRow, SYSTEM_HIBERNATE_DELAY_NAME,
        SystemHibernateDelayRow,
    },
    pause_blocker_indicators::{
        BlockerKey, PauseBlockerRow, pause_title,
        scheduled_shutdown::{SCHEDULED_SHUTDOWN_NAME, ScheduledShutdownRow},
    },
    pause_group_elements::{IDLE_CHAIN_INSTANCE, IDLE_CHAIN_TITLE, IdleTimelineRow, TIMELINE_NAME},
    stage_timer_row::{StageTimerMessage, StageTimerRow},
};
use crate::group_indicators::{
    node_tree::{
        BusLink, GroupState, IndicatorState, NodeAction, NodeStateMessage, RestoredStates,
    },
    slider_control::ControlMessage,
};

pub struct IdlePauseGroups {
    pub readings: IdleReadings,
    pub timeline: IdleTimelineRow,
    pub lock_timer: StageTimerRow,
    pub screen_off_timer: StageTimerRow,
    pub sleep_timer: StageTimerRow,
    pub hibernate_timer: StageTimerRow,
    pub power_off_timer: StageTimerRow,
    pub standby: StandbyRow,
    pub blocker_rows: Vec<PauseBlockerRow>,
    pub system_hibernate_delay: SystemHibernateDelayRow,
    pub hibernate_delay_failure: HibernateDelayFailureRow,
    pub scheduled_shutdown: ScheduledShutdownRow,
    pub stored: RestoredStates,
    pub state: GroupState,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum IdlePauseMessage {
    Loaded(Timeouts),
    ExternalPowerStandbyLoaded(ExternalPowerStandby),
    ScreenPowerChangedByIdleAction(ScreenEdge),
    ScreenOffOverridden(ScreenOffOverride),
    SleepObstacles(Box<SnapshotDelivery<SleepObstacles>>),
    IdleInhibitors(Box<SnapshotDelivery<ScreenSaverInhibitors>>),
    HibernateDelay(Box<SnapshotDelivery<HibernateDelay>>),
    HibernateDelayApplied(Result<(), UnitChangeFailure>),
    TimeoutPersisted(IdleAction, ControlMessage),
    Timeline(NodeStateMessage),
    StageTimer(IdleAction, StageTimerMessage),
    Standby(StandbyMessage),
    Blocker(BlockerKey, NodeStateMessage),
    SystemHibernateDelay(NodeStateMessage),
    HibernateDelayFailure(NodeStateMessage),
    ScheduledShutdown(NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for IdlePauseMessage {
    fn from(message: NodeStateMessage) -> Self {
        IdlePauseMessage::State(message)
    }
}

impl Default for IdlePauseGroups {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::IdleTimeouts,
            IDLE_CHAIN_INSTANCE,
        ));
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
        let timer_row = |stage| StageTimerRow {
            stage,
            state: row_state(pause_title(stage)),
        };
        Self {
            session_bus: BusLink::Disconnected,
            system_bus: BusLink::Disconnected,
            readings: IdleReadings::default(),
            timeline: IdleTimelineRow {
                state: row_state(TIMELINE_NAME),
            },
            lock_timer: timer_row(IdleAction::Lock),
            screen_off_timer: timer_row(IdleAction::ScreenOff),
            sleep_timer: timer_row(IdleAction::Sleep),
            hibernate_timer: timer_row(IdleAction::Hibernate),
            power_off_timer: timer_row(IdleAction::PowerOff),
            standby: StandbyRow {
                state: row_state(STANDBY_ON_MAINS_NAME),
            },
            blocker_rows: Vec::new(),
            system_hibernate_delay: SystemHibernateDelayRow {
                state: row_state(SYSTEM_HIBERNATE_DELAY_NAME),
            },
            hibernate_delay_failure: HibernateDelayFailureRow {
                state: row_state(HIBERNATE_DELAY_FAILURE_NAME),
            },
            scheduled_shutdown: ScheduledShutdownRow {
                state: row_state(SCHEDULED_SHUTDOWN_NAME),
            },
            stored: RestoredStates::Unrestored,
            state,
        }
    }
}

impl IdlePauseGroups {
    pub fn load() -> Task<IdlePauseMessage> {
        IdleReadings::load()
    }

    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IDLE_CHAIN_TITLE)
    }

    #[must_use]
    pub fn icon_view<'node>(
        &self,
        config: &Config,
        look: StatusLook,
    ) -> Element<'node, IdlePauseMessage> {
        status_glyph(
            IconGlyph::from(Phosphor::Moon(Weight::Regular)),
            look,
            config.theme.font.icon_size_px,
        )
    }

    pub(super) fn timer_row(&self, stage: IdleAction) -> &StageTimerRow {
        match stage {
            IdleAction::Lock => &self.lock_timer,
            IdleAction::ScreenOff => &self.screen_off_timer,
            IdleAction::Sleep => &self.sleep_timer,
            IdleAction::Hibernate => &self.hibernate_timer,
            IdleAction::PowerOff => &self.power_off_timer,
        }
    }

    pub(super) fn timer_row_mut(&mut self, stage: IdleAction) -> &mut StageTimerRow {
        match stage {
            IdleAction::Lock => &mut self.lock_timer,
            IdleAction::ScreenOff => &mut self.screen_off_timer,
            IdleAction::Sleep => &mut self.sleep_timer,
            IdleAction::Hibernate => &mut self.hibernate_timer,
            IdleAction::PowerOff => &mut self.power_off_timer,
        }
    }

    pub(super) fn with_reconciled_blockers(
        &mut self,
        task: Task<IdlePauseMessage>,
    ) -> NodeAction<IdlePauseMessage> {
        let mut previous_rows = std::mem::take(&mut self.blocker_rows);
        let blockers = self.readings.pause_blockers.clone();
        blockers.into_iter().for_each(|blocker| {
            let key = BlockerKey::from(&blocker);
            let state = if let Some(position) = previous_rows
                .iter()
                .position(|row| BlockerKey::from(&row.blocker) == key)
            {
                previous_rows.swap_remove(position).state
            } else {
                let mut state = IndicatorState::from(
                    self.state
                        .row_key(NodeName::Named(blocker.holder.clone().into())),
                );
                self.stored.prepare(&mut state, &self.state.setting());
                state
            };
            self.blocker_rows.push(PauseBlockerRow { blocker, state });
        });
        task.into()
    }
}
