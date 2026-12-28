use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::journal_indicators::JournalIndicatorKey,
};
use sottomano_system_readings::{
    Source,
    systemd_units_journal::{
        SystemdUnitScope,
        journal_coredumps::{CoredumpEntriesSource, CoredumpEntry},
        journal_kernel_errors::{RepeatedKernelMessage, RepeatedKernelMessagesSource},
        journal_oom_kills::{OomKillEntriesSource, OomKillEntry},
        journal_service_errors::{ServiceErrorEntriesSource, ServiceErrorEntry},
    },
};
use sottomano_toml_config::Config;

use super::{
    coredump_log::CoredumpLog, kernel_log::KernelLog, oom_kill_log::OomKillLog,
    service_errors::ServiceErrorLog,
};

#[derive(Debug, Clone)]
pub enum JournalIndicatorMessage {
    KernelMessages(
        Result<Vec<RepeatedKernelMessage>, <RepeatedKernelMessagesSource as Source>::SourceError>,
    ),
    ServiceErrors(
        Result<Vec<ServiceErrorEntry>, <ServiceErrorEntriesSource as Source>::SourceError>,
    ),
    Coredumps(Result<Vec<CoredumpEntry>, <CoredumpEntriesSource as Source>::SourceError>),
    OomKills(Result<Vec<OomKillEntry>, <OomKillEntriesSource as Source>::SourceError>),
    OpenJournal,
}

#[derive(Debug, Clone)]
pub enum JournalScopeMessage {
    Indicator(KeyedChildEvent<JournalIndicatorKey, JournalIndicatorMessage>),
    State(NodeStateMessage),
}

pub struct JournalScopeGroup {
    pub unit_scope: SystemdUnitScope,
    pub indicators: ChildNodes<JournalScopeGroup>,
    pub state: GroupState,
}

impl From<SystemdUnitScope> for JournalScopeGroup {
    fn from(unit_scope: SystemdUnitScope) -> Self {
        let family = match unit_scope {
            SystemdUnitScope::SystemWide => IndicatorGroupFamily::SystemJournal,
            SystemdUnitScope::UserSession => IndicatorGroupFamily::UserJournal,
        };
        let state = GroupState::from(IndicatorGroupKey::sole(family));
        let unit_logs = ChildNodes::default()
            .quiet(
                &state,
                JournalIndicatorKey::ServiceErrors,
                ServiceErrorLog::from(unit_scope),
            )
            .quiet(
                &state,
                JournalIndicatorKey::Coredumps,
                CoredumpLog::from(unit_scope),
            )
            .quiet(
                &state,
                JournalIndicatorKey::OomKills,
                OomKillLog::from(unit_scope),
            );
        let indicators = match unit_scope {
            SystemdUnitScope::SystemWide => {
                unit_logs.quiet(&state, JournalIndicatorKey::KernelLog, KernelLog::default())
            }
            SystemdUnitScope::UserSession => unit_logs,
        };
        Self {
            unit_scope,
            indicators,
            state,
        }
    }
}

impl From<KeyedChildEvent<JournalIndicatorKey, JournalIndicatorMessage>> for JournalScopeMessage {
    fn from(event: KeyedChildEvent<JournalIndicatorKey, JournalIndicatorMessage>) -> Self {
        JournalScopeMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for JournalScopeMessage {
    fn from(message: NodeStateMessage) -> Self {
        JournalScopeMessage::State(message)
    }
}

impl Index<JournalIndicatorKey> for JournalScopeGroup {
    type Output = dyn IndicatorNode<JournalScopeGroup>;

    fn index(&self, key: JournalIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for JournalScopeGroup {
    type ChildKey = JournalIndicatorKey;
    type Child = dyn IndicatorNode<JournalScopeGroup>;
    type ChildMessage = JournalIndicatorMessage;
    type ChildInput<'parent> = ();
    type Message = JournalScopeMessage;

    fn child_keys(&self) -> impl Iterator<Item = JournalIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for JournalScopeGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.state.key.family.title())
    }
}

impl JournalScopeGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, JournalScopeMessage>> {
        self.indicators
            .menu_rows((), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, JournalScopeMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(match self.unit_scope {
                    SystemdUnitScope::SystemWide => Phosphor::Scroll(Weight::Regular),
                    SystemdUnitScope::UserSession => Phosphor::UserList(Weight::Regular),
                })
                .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            (),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators.named_card(row, (), config, clock)
    }

    pub fn update(
        &mut self,
        message: JournalScopeMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<JournalScopeMessage> {
        match message {
            JournalScopeMessage::Indicator(KeyedChildEvent { key, event }) => self
                .indicators
                .update(key, event, (), &self.state, config, clock),
            JournalScopeMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<JournalScopeMessage> {
        self.indicators.subscription((), &self.state, config)
    }
}
