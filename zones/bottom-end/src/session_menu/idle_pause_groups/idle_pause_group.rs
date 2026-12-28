use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use iced::Subscription;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures,
        NodeStateMessage, panel_node::PanelNode,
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
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey},
    indicator_keys::idle_pause_indicators::IdlePauseIndicatorKey,
    menu_handles::menu_group_keys::SessionGroupKey,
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
use crate::session_menu::{SessionInput, SessionMenu, menu_routing::SessionMenuMessage};

const IDLE_CHAIN_INSTANCE: &str = "chain";
const IDLE_CHAIN_TITLE: &str = "Idle";

pub struct IdlePauseGroups {
    pub indicators: BTreeMap<IdlePauseIndicatorKey, Box<dyn IndicatorNode<IdlePauseGroups>>>,
    pub state: GroupState,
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
        let stage_timers = [
            IdleAction::Lock,
            IdleAction::ScreenOff,
            IdleAction::Sleep,
            IdleAction::Hibernate,
            IdleAction::PowerOff,
        ]
        .map(
            |stage| -> (IdlePauseIndicatorKey, Box<dyn IndicatorNode<Self>>) {
                (
                    IdlePauseIndicatorKey::from(stage),
                    Box::new(StageTimer::from(stage)),
                )
            },
        );
        let chain_indicators: [(IdlePauseIndicatorKey, Box<dyn IndicatorNode<Self>>); 5] = [
            (
                IdlePauseIndicatorKey::Timeline,
                Box::new(IdleTimelineIndicator::default()),
            ),
            (
                IdlePauseIndicatorKey::StandbyOnMains,
                Box::new(standby_on_mains_switch()),
            ),
            (
                IdlePauseIndicatorKey::SystemHibernateDelay,
                Box::new(SystemHibernateDelay::default()),
            ),
            (
                IdlePauseIndicatorKey::HibernateDelayFailure,
                Box::new(HibernateDelayFailure::default()),
            ),
            (
                IdlePauseIndicatorKey::ScheduledShutdown,
                Box::new(ScheduledShutdownIndicator::default()),
            ),
        ];
        Self {
            indicators: stage_timers.into_iter().chain(chain_indicators).collect(),
            state: GroupState::from(IndicatorGroupKey::durable(
                IndicatorGroupFamily::IdleTimeouts,
                IDLE_CHAIN_INSTANCE,
            )),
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for IdlePauseGroups {
    type ChildKey = IdlePauseIndicatorKey;
    type Child = dyn IndicatorNode<IdlePauseGroups>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = &'parent IdleChainState;
    type Message = IdlePauseMessage;

    fn child_keys(&self) -> impl Iterator<Item = IdlePauseIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for IdlePauseGroups {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IDLE_CHAIN_TITLE)
    }
}

impl GroupNode for IdlePauseGroups {
    type Parent = SessionMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: SessionInput<'node>) -> &'node IdleChainState {
        input.chain_state
    }

    fn headline<'node>(
        &'node self,
        input: SessionInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: status_glyph(
                IconGlyph::from(Phosphor::Moon(Weight::Regular)),
                input.chain_state.headline_state(),
                config.theme.font.icon_size_px,
            ),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn subscription(
        &self,
        _input: SessionInput<'_>,
        _config: &Config,
    ) -> Subscription<IdlePauseMessage> {
        Subscription::none()
    }

    fn update(
        &mut self,
        message: IdlePauseMessage,
        _input: SessionInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<IdlePauseMessage> {
        match message {
            IdlePauseMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => Self::indicator_state_changed(&mut self.indicators, key, message, &self.state),
            IdlePauseMessage::State(message) => {
                Self::group_state_changed(&mut self.indicators, message, &mut self.state)
            }
            _ => unreachable!("the menu's idle chain control handles every other message"),
        }
    }

    fn parent_reading_changed(
        &mut self,
        input: SessionInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<IdlePauseMessage> {
        Self::readings_changed(
            &mut self.indicators,
            |changed_key| *changed_key == IdlePauseIndicatorKey::ScheduledShutdown,
            input.chain_state,
            &self.state,
            config,
            clock,
        )
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.state.liveness()
    }
}

impl From<KeyedGroupMessage<SessionGroupKey, IdlePauseMessage>> for SessionMenuMessage {
    fn from(keyed: KeyedGroupMessage<SessionGroupKey, IdlePauseMessage>) -> Self {
        SessionMenuMessage::IdlePause(keyed.message)
    }
}

impl TryFrom<SessionMenuMessage> for IdlePauseMessage {
    type Error = SessionMenuMessage;

    fn try_from(message: SessionMenuMessage) -> Result<Self, SessionMenuMessage> {
        match message {
            SessionMenuMessage::IdlePause(message) => Ok(message),
            other => Err(other),
        }
    }
}
