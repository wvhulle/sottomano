use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::{Element, Task};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        BusLink, CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, NodeGestures, NodeStateMessage, panel_node::PanelNode,
    },
    menu_update::ScreenOffOverride,
    setting_indicators::SettingMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::idle_pause_indicators::IdlePauseIndicatorKey,
    shell_theme::engaged_looks::status_glyph,
};
use sottomano_system_ids::ProcessId;
use sottomano_system_readings::{
    Source,
    login_session_presence::{
        compositor_idle_inhibition::{CompositorIdleInhibition, CompositorIdleInhibitionSource},
        focus_time_ledger::ScreenEdge,
        idle_session_actions::IdleAction,
        kernel_sleep_obstacles::{SleepObstacles, SleepObstaclesSource},
        screensaver_bus_idle_inhibitors::{ScreenSaverInhibitors, ScreenSaverInhibitorsSource},
        session_power_actions::SessionAction,
        system_hibernate_delay::{HibernateDelay, HibernateDelaySource},
    },
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
    systemd_units_journal::unit_active_state::UnitChangeFailure,
};
use sottomano_toml_config::Config;

use super::{
    IdleChainState, Timeouts,
    external_power_standby::{ExternalPowerStandby, standby_on_mains_switch},
    hibernate_delay::{HibernateDelayFailure, SystemHibernateDelay},
    pause_blocker_indicators::scheduled_shutdown::ScheduledShutdownIndicator,
    pause_group_elements::IdleTimelineIndicator,
    stage_timer::StageTimer,
};

const IDLE_CHAIN_INSTANCE: &str = "chain";
const IDLE_CHAIN_TITLE: &str = "Idle";

pub struct IdlePauseGroups {
    pub chain_state: IdleChainState,
    pub indicators: ChildNodes<IdlePauseGroups>,
    pub state: GroupState,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
    pub compositor_window_pids: Vec<ProcessId>,
}

#[derive(Debug, Clone)]
pub enum IdlePauseMessage {
    CompositorWindowPids(Vec<ProcessId>),
    IdleActionDue(SessionAction),
    Loaded(Timeouts),
    ExternalPowerStandbyLoaded(ExternalPowerStandby),
    ScreenPowerChangedByIdleAction(ScreenEdge),
    ScreenOffOverridden(ScreenOffOverride),
    SleepObstacles(Box<Result<SleepObstacles, <SleepObstaclesSource as Source>::SourceError>>),
    IdleInhibitors(
        Box<Result<ScreenSaverInhibitors, <ScreenSaverInhibitorsSource as Source>::SourceError>>,
    ),
    IdleInhibition(
        Box<
            Result<
                CompositorIdleInhibition,
                <CompositorIdleInhibitionSource as Source>::SourceError,
            >,
        >,
    ),
    HibernateDelay(Box<Result<HibernateDelay, <HibernateDelaySource as Source>::SourceError>>),
    HibernateDelayApplied(Result<(), UnitChangeFailure>),
    Indicator(KeyedChildEvent<IdlePauseIndicatorKey, SettingMessage>),
    State(NodeStateMessage),
}

impl Default for IdlePauseGroups {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::durable(
            IndicatorGroupFamily::IdleTimeouts,
            IDLE_CHAIN_INSTANCE,
        ));
        let stage_timers = [
            IdleAction::Lock,
            IdleAction::ScreenOff,
            IdleAction::Sleep,
            IdleAction::Hibernate,
            IdleAction::PowerOff,
        ]
        .into_iter()
        .fold(ChildNodes::default(), |indicators, stage| {
            indicators.quiet(
                &state,
                IdlePauseIndicatorKey::from(stage),
                StageTimer::from(stage),
            )
        });
        let indicators = stage_timers
            .quiet(
                &state,
                IdlePauseIndicatorKey::Timeline,
                IdleTimelineIndicator::default(),
            )
            .quiet(
                &state,
                IdlePauseIndicatorKey::StandbyOnMains,
                standby_on_mains_switch(),
            )
            .quiet(
                &state,
                IdlePauseIndicatorKey::SystemHibernateDelay,
                SystemHibernateDelay::default(),
            )
            .quiet(
                &state,
                IdlePauseIndicatorKey::HibernateDelayFailure,
                HibernateDelayFailure::default(),
            )
            .quiet(
                &state,
                IdlePauseIndicatorKey::ScheduledShutdown,
                ScheduledShutdownIndicator::default(),
            );
        Self {
            session_bus: BusLink::Connecting,
            system_bus: BusLink::Connecting,
            compositor_window_pids: Vec::new(),
            chain_state: IdleChainState::default(),
            indicators,
            state,
        }
    }
}

impl From<KeyedChildEvent<IdlePauseIndicatorKey, SettingMessage>> for IdlePauseMessage {
    fn from(event: KeyedChildEvent<IdlePauseIndicatorKey, SettingMessage>) -> Self {
        IdlePauseMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for IdlePauseMessage {
    fn from(message: NodeStateMessage) -> Self {
        IdlePauseMessage::State(message)
    }
}

impl Index<IdlePauseIndicatorKey> for IdlePauseGroups {
    type Output = dyn IndicatorNode<IdlePauseGroups>;

    fn index(&self, key: IdlePauseIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for IdlePauseGroups {
    type ChildKey = IdlePauseIndicatorKey;
    type Child = dyn IndicatorNode<IdlePauseGroups>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = &'parent IdleChainState;
    type Message = IdlePauseMessage;

    fn child_keys(&self) -> impl Iterator<Item = IdlePauseIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for IdlePauseGroups {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IDLE_CHAIN_TITLE)
    }
}

impl IdlePauseGroups {
    pub fn load() -> Task<IdlePauseMessage> {
        IdleChainState::load()
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, IdlePauseMessage>> {
        self.indicators
            .menu_rows(&self.chain_state, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, IdlePauseMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: status_glyph(
                    IconGlyph::from(Phosphor::Moon(Weight::Regular)),
                    self.chain_state.headline_state(),
                    config.theme.font.icon_size_px,
                ),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            &self.chain_state,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators
            .named_card(row, &self.chain_state, config, clock)
    }
}
