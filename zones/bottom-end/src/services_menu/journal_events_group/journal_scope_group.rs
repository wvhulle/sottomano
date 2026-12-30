use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, NodeAction, NodeGestures, NodeStateMessage,
    group_state_changed, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::journal_indicators::JournalIndicatorKey,
    menu_handles::menu_group_keys::ServicesGroupKey,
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
use crate::services_menu::{ServicesMenu, menu_routing::ServicesMenuMessage};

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
    pub indicators: BTreeMap<JournalIndicatorKey, Box<dyn IndicatorNode<JournalScopeGroup>>>,
    pub state: GroupState,
}

impl From<SystemdUnitScope> for JournalScopeGroup {
    fn from(unit_scope: SystemdUnitScope) -> Self {
        let state = GroupState::default();
        let unit_logs: [(
            JournalIndicatorKey,
            Box<dyn IndicatorNode<JournalScopeGroup>>,
        ); 3] = [
            (
                JournalIndicatorKey::ServiceErrors,
                Box::new(ServiceErrorLog::from(unit_scope)),
            ),
            (
                JournalIndicatorKey::Coredumps,
                Box::new(CoredumpLog::from(unit_scope)),
            ),
            (
                JournalIndicatorKey::OomKills,
                Box::new(OomKillLog::from(unit_scope)),
            ),
        ];
        let kernel_log: Vec<(
            JournalIndicatorKey,
            Box<dyn IndicatorNode<JournalScopeGroup>>,
        )> = match unit_scope {
            SystemdUnitScope::SystemWide => vec![(
                JournalIndicatorKey::KernelLog,
                Box::new(KernelLog::default()),
            )],
            SystemdUnitScope::UserSession => Vec::new(),
        };
        let indicators = unit_logs.into_iter().chain(kernel_log).collect();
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for JournalScopeGroup {
    type ChildKey = JournalIndicatorKey;
    type Child = dyn IndicatorNode<JournalScopeGroup>;
    type ChildMessage = JournalIndicatorMessage;
    type ChildInput<'parent> = ();
    type Message = JournalScopeMessage;

    fn child_keys(&self) -> impl Iterator<Item = JournalIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for JournalScopeGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let family = match self.unit_scope {
            SystemdUnitScope::SystemWide => IndicatorGroupFamily::SystemJournal,
            SystemdUnitScope::UserSession => IndicatorGroupFamily::UserJournal,
        };
        formatter.write_str(family.title())
    }
}

impl JournalScopeGroup {
    const fn scope_glyph(&self) -> Phosphor {
        match self.unit_scope {
            SystemdUnitScope::SystemWide => Phosphor::Scroll(Weight::Regular),
            SystemdUnitScope::UserSession => Phosphor::UserList(Weight::Regular),
        }
    }
}

impl GroupNode for JournalScopeGroup {
    type Parent = ServicesMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input(&self, (): ()) {}

    fn node_glyph(&self) -> IconGlyph {
        self.scope_glyph().into()
    }

    fn headline<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: IconGlyph::from(self.scope_glyph())
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &ServicesGroupKey,
        message: JournalScopeMessage,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<JournalScopeMessage> {
        match message {
            JournalScopeMessage::Indicator(KeyedChildEvent { key, event }) => {
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    (),
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            JournalScopeMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(&self, _input: (), config: &Config) -> Subscription<JournalScopeMessage> {
        self.indicator_subscriptions((), &self.state, config)
    }
}

impl From<KeyedGroupMessage<ServicesGroupKey, JournalScopeMessage>> for ServicesMenuMessage {
    fn from(keyed: KeyedGroupMessage<ServicesGroupKey, JournalScopeMessage>) -> Self {
        match keyed.key {
            ServicesGroupKey::SystemJournal => ServicesMenuMessage::SystemJournal(keyed.message),
            ServicesGroupKey::UserJournal => ServicesMenuMessage::UserJournal(keyed.message),
            _ => unreachable!("another group cannot send this group's messages"),
        }
    }
}

impl TryFrom<ServicesMenuMessage> for JournalScopeMessage {
    type Error = ServicesMenuMessage;

    fn try_from(message: ServicesMenuMessage) -> Result<Self, ServicesMenuMessage> {
        match message {
            ServicesMenuMessage::SystemJournal(message)
            | ServicesMenuMessage::UserJournal(message) => Ok(message),
            other => Err(other),
        }
    }
}
