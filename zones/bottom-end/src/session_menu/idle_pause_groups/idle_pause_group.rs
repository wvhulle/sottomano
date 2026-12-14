use std::sync::Arc;

use iced::{Element, Task};
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{BusLink, GroupState, IndicatorState, NodeStateMessage, RestoredStates},
        slider_control::ControlMessage,
    },
    menu_update::ScreenOffOverride,
};
use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    login_session_presence::{
        compositor_idle_inhibition::CompositorIdleInhibition, focus_time_ledger::ScreenEdge,
        idle_session_actions::IdleAction, kernel_sleep_obstacles::SleepObstacles,
        screensaver_bus_idle_inhibitors::ScreenSaverInhibitors,
        session_power_actions::SessionAction, system_hibernate_delay::HibernateDelay,
    },
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
    systemd_units_journal::unit_active_state::UnitChangeFailure,
};
use sottomano_toml_config::Config;

use super::{
    IdleChainState, Timeouts,
    external_power_standby::{
        ExternalPowerStandby, STANDBY_ON_MAINS_NAME, StandbyMessage, StandbyRow,
    },
    hibernate_delay::{
        HIBERNATE_DELAY_FAILURE_NAME, HibernateDelayFailureRow, SYSTEM_HIBERNATE_DELAY_NAME,
        SystemHibernateDelayRow,
    },
    pause_blocker_indicators::{
        pause_title,
        scheduled_shutdown::{SCHEDULED_SHUTDOWN_NAME, ScheduledShutdownRow},
    },
    pause_group_elements::{IDLE_CHAIN_INSTANCE, IdleTimelineRow, TIMELINE_NAME},
    stage_timer_row::{StageTimerMessage, StageTimerRow},
};

pub struct IdlePauseGroups {
    pub chain_state: IdleChainState,
    pub timeline: IdleTimelineRow,
    pub lock_timer: StageTimerRow,
    pub screen_off_timer: StageTimerRow,
    pub sleep_timer: StageTimerRow,
    pub hibernate_timer: StageTimerRow,
    pub power_off_timer: StageTimerRow,
    pub standby: StandbyRow,
    pub system_hibernate_delay: SystemHibernateDelayRow,
    pub hibernate_delay_failure: HibernateDelayFailureRow,
    pub scheduled_shutdown: ScheduledShutdownRow,
    pub stored: RestoredStates,
    pub state: GroupState,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
    pub compositor_window_pids: Vec<u32>,
}

#[derive(Debug, Clone)]
pub enum IdlePauseMessage {
    CompositorWindowPids(Vec<u32>),
    IdleActionDue(SessionAction),
    Loaded(Timeouts),
    ExternalPowerStandbyLoaded(ExternalPowerStandby),
    ScreenPowerChangedByIdleAction(ScreenEdge),
    ScreenOffOverridden(ScreenOffOverride),
    SleepObstacles(Box<Result<Arc<SleepObstacles>, <SleepObstacles as Source>::SourceError>>),
    IdleInhibitors(
        Box<Result<Arc<ScreenSaverInhibitors>, <ScreenSaverInhibitors as Source>::SourceError>>,
    ),
    IdleInhibition(
        Box<
            Result<
                Arc<CompositorIdleInhibition>,
                <CompositorIdleInhibition as Source>::SourceError,
            >,
        >,
    ),
    HibernateDelay(Box<Result<Arc<HibernateDelay>, <HibernateDelay as Source>::SourceError>>),
    HibernateDelayApplied(Result<(), UnitChangeFailure>),
    TimeoutPersisted(IdleAction, ControlMessage),
    Timeline(NodeStateMessage),
    StageTimer(IdleAction, StageTimerMessage),
    Standby(StandbyMessage),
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
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        let timer_row = |stage| StageTimerRow {
            stage,
            state: row_state(pause_title(stage)),
        };
        Self {
            session_bus: BusLink::Disconnected,
            system_bus: BusLink::Disconnected,
            compositor_window_pids: Vec::new(),
            chain_state: IdleChainState::default(),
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
        IdleChainState::load()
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
}
