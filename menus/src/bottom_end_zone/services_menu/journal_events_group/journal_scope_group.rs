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
    service_errors::{ServiceErrorLog, ServiceErrorLogMessage, ServiceErrorsInput},
};
use crate::{
    bottom_end_zone::services_menu::row_shown,
    group_indicators::{
        node_tree::{
            AlertDeclaration, GroupState, IndicatorState, NodeAction, NodePlace, NodeStateMessage,
            PanelItem, PanelNode, PinState,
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

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, JournalScopeMessage>> {
        self.placed_rows(
            config,
            clock,
            NodePlace::MenuRow(layout),
            IndicatorState::menu_item,
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        placed: impl Fn(&IndicatorState, Element<'node, JournalScopeMessage>) -> Placed,
    ) -> Vec<Placed> {
        [
            row_shown(
                place,
                self.kernel_log.presence(clock.wall),
                self.kernel_log.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.kernel_log.state,
                    self.kernel_log
                        .view(config, clock, place)
                        .map(JournalScopeMessage::KernelLog),
                )
            }),
            row_shown(
                place,
                self.service_errors.presence(clock.wall),
                self.service_errors.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.service_errors.state,
                    self.service_errors
                        .view(
                            config,
                            clock,
                            ServiceErrorsInput {
                                now: clock.wall,
                                place,
                            },
                        )
                        .map(JournalScopeMessage::ServiceErrors),
                )
            }),
            row_shown(
                place,
                self.coredumps.presence(clock.wall),
                self.coredumps.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.coredumps.state,
                    self.coredumps
                        .view(config, clock, place)
                        .map(JournalScopeMessage::Coredumps),
                )
            }),
            row_shown(
                place,
                self.oom_kills.presence(clock.wall),
                self.oom_kills.state.effective_pin(),
            )
            .then(|| {
                placed(
                    &self.oom_kills.state,
                    self.oom_kills
                        .view(config, clock, place)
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
                .update(KernelLogMessage::State(message.clone()), config, clock)
                .map(JournalScopeMessage::KernelLog),
            self.service_errors
                .update(
                    ServiceErrorLogMessage::State(message.clone()),
                    config,
                    clock,
                )
                .map(JournalScopeMessage::ServiceErrors),
            self.coredumps
                .update(CoredumpLogMessage::State(message.clone()), config, clock)
                .map(JournalScopeMessage::Coredumps),
            self.oom_kills
                .update(OomKillLogMessage::State(message.clone()), config, clock)
                .map(JournalScopeMessage::OomKills),
        ])
    }
}

impl PanelNode for JournalScopeGroup {
    type Message = JournalScopeMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, JournalScopeMessage> {
        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(Row::new())
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            NodePlace::Handle(Engagement::default()),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        NodePlace::PanelItem,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            NodePlace::Handle(_) => row![self.icon_view(config)]
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn update(
        &mut self,
        message: JournalScopeMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<JournalScopeMessage> {
        match message {
            JournalScopeMessage::KernelLog(message) => self
                .kernel_log
                .update(message, config, clock)
                .map(JournalScopeMessage::KernelLog),
            JournalScopeMessage::ServiceErrors(message) => self
                .service_errors
                .update(message, config, clock)
                .map(JournalScopeMessage::ServiceErrors),
            JournalScopeMessage::Coredumps(message) => self
                .coredumps
                .update(message, config, clock)
                .map(JournalScopeMessage::Coredumps),
            JournalScopeMessage::OomKills(message) => self
                .oom_kills
                .update(message, config, clock)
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
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.forward_to_rows(&inherit, config, clock)])
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<JournalScopeMessage> {
        Subscription::batch([
            self.kernel_log
                .subscription(config)
                .map(JournalScopeMessage::KernelLog),
            self.service_errors
                .subscription(config)
                .map(JournalScopeMessage::ServiceErrors),
            self.coredumps
                .subscription(config)
                .map(JournalScopeMessage::Coredumps),
            self.oom_kills
                .subscription(config)
                .map(JournalScopeMessage::OomKills),
        ])
    }
}

impl JournalScopeGroup {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(self.family().title())
    }

    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        match row {
            name if *name == self.kernel_log.name() => Some(
                self.kernel_log
                    .gestures(config, NodePlace::PanelItem)
                    .hover_card(self.kernel_log.sections(clock.wall)),
            ),
            name if *name == self.service_errors.name() => Some(
                self.service_errors
                    .gestures(
                        config,
                        ServiceErrorsInput {
                            now: clock.wall,
                            place: NodePlace::PanelItem,
                        },
                    )
                    .hover_card(self.service_errors.sections(clock.wall)),
            ),
            name if *name == self.coredumps.name() => Some(
                self.coredumps
                    .gestures(config, NodePlace::PanelItem)
                    .hover_card(self.coredumps.sections(clock.wall)),
            ),
            name if *name == self.oom_kills.name() => Some(
                self.oom_kills
                    .gestures(config, NodePlace::PanelItem)
                    .hover_card(self.oom_kills.sections(clock.wall)),
            ),
            _ => None,
        }
    }
}
