use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotSource,
    systemd_units_journal::{SystemdUnitScope, journal_service_errors::ServiceErrorEntry},
};
use sottomano_toml_config::Config;

use super::{
    coredump_log::{CoredumpLog, CoredumpLogMessage},
    kernel_log::{KernelLog, KernelLogMessage},
    oom_kill_log::{OomKillLog, OomKillLogMessage},
    service_errors::{ServiceErrorLog, ServiceErrorLogMessage, ServiceErrorsFromParent},
};
use crate::{
    bottom_end_zone::services_menu::row_shown,
    group_indicators::{
        node_tree::{
            AlertDeclaration, CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction,
            NodeStateMessage, PanelItem, PanelNode, PinState,
        },
        subscribed_snapshot::SubscribedSnapshot,
    },
};

pub struct JournalScopeGroup {
    pub unit_scope: SystemdUnitScope,
    pub kernel_log: KernelLog,
    pub service_errors: ServiceErrorLog,
    pub coredumps: CoredumpLog,
    pub oom_kills: OomKillLog,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum JournalScopeMessage {
    KernelLog(KernelLogMessage),
    ServiceErrors(ServiceErrorLogMessage),
    Coredumps(CoredumpLogMessage),
    OomKills(OomKillLogMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for JournalScopeMessage {
    fn from(message: NodeStateMessage) -> Self {
        JournalScopeMessage::State(message)
    }
}

impl From<SystemdUnitScope> for JournalScopeGroup {
    fn from(unit_scope: SystemdUnitScope) -> Self {
        let family = match unit_scope {
            SystemdUnitScope::SystemWide => IndicatorGroupFamily::SystemJournal,
            SystemdUnitScope::UserSession => IndicatorGroupFamily::UserJournal,
        };
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(IndicatorGroupIdentity::sole(family))
        };
        let row_state = |name| IndicatorState {
            alerting: AlertDeclaration::Declared,
            ..IndicatorState::from(state.row_key(NodeName::fixed(name)))
        };
        Self {
            kernel_log: KernelLog {
                unit_scope,
                entries: SubscribedSnapshot::default(),
                state: row_state("Kernel log"),
            },
            service_errors: ServiceErrorLog {
                unit_scope,
                entries: SubscribedSnapshot::default(),
                state: row_state(Vec::<ServiceErrorEntry>::NAME),
            },
            coredumps: CoredumpLog {
                unit_scope,
                entries: SubscribedSnapshot::default(),
                state: row_state("Coredumps"),
            },
            oom_kills: OomKillLog {
                unit_scope,
                entries: SubscribedSnapshot::default(),
                state: row_state("OOM kills"),
            },
            unit_scope,
            state,
        }
    }
}

impl JournalScopeGroup {
    #[must_use]
    pub fn family(&self) -> IndicatorGroupFamily {
        self.state.identity.family
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, JournalScopeMessage> {
        IconGlyph::from(match self.unit_scope {
            SystemdUnitScope::SystemWide => Phosphor::Scroll(Weight::Regular),
            SystemdUnitScope::UserSession => Phosphor::UserList(Weight::Regular),
        })
        .view(config.theme.font.icon_size_px, text_color)
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, JournalScopeMessage>> {
        self.placed_rows(
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        placed: impl Fn(&IndicatorState, Element<'node, JournalScopeMessage>) -> Placed,
    ) -> Vec<Placed> {
        [
            row_shown(
                place,
                self.kernel_log.presence(clock.wall),
                self.kernel_log.state.effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.kernel_log.state,
                    self.kernel_log
                        .view(config, clock, place, (), &self.state)
                        .map(JournalScopeMessage::KernelLog),
                )
            }),
            row_shown(
                place,
                self.service_errors.presence(clock.wall),
                self.service_errors.state.effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.service_errors.state,
                    self.service_errors
                        .view(
                            config,
                            clock,
                            place,
                            ServiceErrorsFromParent { now: clock.wall },
                            &self.state,
                        )
                        .map(JournalScopeMessage::ServiceErrors),
                )
            }),
            row_shown(
                place,
                self.coredumps.presence(clock.wall),
                self.coredumps.state.effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.coredumps.state,
                    self.coredumps
                        .view(config, clock, place, (), &self.state)
                        .map(JournalScopeMessage::Coredumps),
                )
            }),
            row_shown(
                place,
                self.oom_kills.presence(clock.wall),
                self.oom_kills.state.effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.oom_kills.state,
                    self.oom_kills
                        .view(config, clock, place, (), &self.state)
                        .map(JournalScopeMessage::OomKills),
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<JournalScopeMessage> {
        NodeAction::Batch(vec![
            self.kernel_log
                .update(
                    KernelLogMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(JournalScopeMessage::KernelLog),
            self.service_errors
                .update(
                    ServiceErrorLogMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(JournalScopeMessage::ServiceErrors),
            self.coredumps
                .update(
                    CoredumpLogMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(JournalScopeMessage::Coredumps),
            self.oom_kills
                .update(
                    OomKillLogMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(JournalScopeMessage::OomKills),
        ])
    }
}

impl PanelNode for JournalScopeGroup {
    type Message = JournalScopeMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, JournalScopeMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(Row::new())
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            DrawPlacement::Handle(Engagement::default()),
                            (),
                            (),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => row![self.icon_view(config)]
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn update(
        &mut self,
        message: JournalScopeMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<JournalScopeMessage> {
        match message {
            JournalScopeMessage::KernelLog(message) => self
                .kernel_log
                .update(message, config, clock, &self.state)
                .map(JournalScopeMessage::KernelLog),
            JournalScopeMessage::ServiceErrors(message) => self
                .service_errors
                .update(message, config, clock, &self.state)
                .map(JournalScopeMessage::ServiceErrors),
            JournalScopeMessage::Coredumps(message) => self
                .coredumps
                .update(message, config, clock, &self.state)
                .map(JournalScopeMessage::Coredumps),
            JournalScopeMessage::OomKills(message) => self
                .oom_kills
                .update(message, config, clock, &self.state)
                .map(JournalScopeMessage::OomKills),
            JournalScopeMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            JournalScopeMessage::State(message) => {
                let changed = self.state.update(message);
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
    ) -> Subscription<JournalScopeMessage> {
        Subscription::batch([
            self.kernel_log
                .subscription(config, &self.state)
                .map(JournalScopeMessage::KernelLog),
            self.service_errors
                .subscription(config, &self.state)
                .map(JournalScopeMessage::ServiceErrors),
            self.coredumps
                .subscription(config, &self.state)
                .map(JournalScopeMessage::Coredumps),
            self.oom_kills
                .subscription(config, &self.state)
                .map(JournalScopeMessage::OomKills),
        ])
    }
}

impl JournalScopeGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(self.family().title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        match row {
            name if *name == self.kernel_log.name() => {
                Some(self.kernel_log.hover_card(config, clock, (), &self.state))
            }
            name if *name == self.service_errors.name() => Some(self.service_errors.hover_card(
                config,
                clock,
                ServiceErrorsFromParent { now: clock.wall },
                &self.state,
            )),
            name if *name == self.coredumps.name() => {
                Some(self.coredumps.hover_card(config, clock, (), &self.state))
            }
            name if *name == self.oom_kills.name() => {
                Some(self.oom_kills.hover_card(config, clock, (), &self.state))
            }
            _ => None,
        }
    }
}
