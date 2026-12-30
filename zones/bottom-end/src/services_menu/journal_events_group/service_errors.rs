use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
    time::SystemTime,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use iced::{
    Alignment, Element, Subscription,
    alignment::Horizontal,
    widget::{Space, row},
};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        ChildEvent, ChildState, GestureResponse, IndicatorNode, Liveness, NodeAction, NodeGestures,
        NodeValue, Presence, PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
    },
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::source_subscription, clock::Clock, terminal_command::TerminalCommand,
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::ValueCell,
    },
    indicator_keys::journal_indicators::JournalIndicatorKey,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    system_protocol_clients::journal_follow::unexpired_events,
    systemd_units_journal::{
        SystemdUnitScope,
        journal_service_errors::{
            ServiceErrorEntriesSource, ServiceErrorEntry, ServiceErrors, UnitErrors,
        },
    },
};
use sottomano_toml_config::Config;

use super::journal_scope_group::{JournalIndicatorMessage, JournalScopeGroup};
use crate::services_menu::journal_events_group::{
    MESSAGE_CAP, service_errors_in_scope, shown_while_alerting,
};

fn unit_errors_table_row(unit_errors: &UnitErrors) -> TableRecord<3> {
    let message: String = unit_errors
        .latest_message
        .chars()
        .take(MESSAGE_CAP)
        .collect();
    TableRecord::with_cells(
        unit_errors.unit.name(),
        [
            ValueCell::Time {
                at: unit_errors.latest.into(),
                format: LocalizedTimeFormat::TimeOfDay,
            },
            ValueCell::Hint(unit_errors.count.to_string()),
            message.into(),
        ],
    )
    .level(unit_errors.severity)
}

fn live_service_errors(
    entries: &[ServiceErrorEntry],
    unit_scope: SystemdUnitScope,
    now: SystemTime,
) -> ServiceErrors {
    unexpired_events(&service_errors_in_scope(entries, unit_scope), now).collect()
}

fn service_errors_state(errors: &ServiceErrors) -> StatusLook {
    StatusLook {
        severity: errors
            .by_unit_oldest_first
            .iter()
            .map(|unit_errors| unit_errors.severity)
            .max()
            .unwrap_or_default(),
        ..StatusLook::default()
    }
}

fn service_errors_panel_visibility(errors: &ServiceErrors) -> Presence {
    shown_while_alerting(
        errors
            .by_unit_oldest_first
            .iter()
            .map(|unit_errors| unit_errors.severity),
    )
}

fn service_errors_section(errors: &ServiceErrors) -> SectionBody {
    if errors.by_unit_oldest_first.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no service errors in the last hour".into()),
        };
    }
    SectionBody {
        caption: Caption::Captioned(
            "Journal entries at err or worse from .service units in the last hour, newest message \
             per service."
                .into(),
        ),
        content: SectionContent::Table(headed_table(
            [
                ColumnHeading::titled("Latest"),
                ColumnHeading::titled("Count"),
                ColumnHeading::titled("Message").align_x(Horizontal::Left),
            ],
            errors
                .by_unit_oldest_first
                .iter()
                .map(unit_errors_table_row),
        )),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ServiceErrorLogSection {
    Entries,
}

pub struct ServiceErrorLog {
    pub state: ChildState,
    pub unit_scope: SystemdUnitScope,
    pub entries: LatestSourceValue<ServiceErrorEntriesSource>,
    pub sections: BTreeMap<ServiceErrorLogSection, SectionNode<ServiceErrorLog>>,
    pub press_states: PressStates<ServiceErrorLog, ()>,
}

impl From<SystemdUnitScope> for ServiceErrorLog {
    fn from(unit_scope: SystemdUnitScope) -> Self {
        Self {
            state: ChildState::default(),
            unit_scope,
            entries: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                ServiceErrorLogSection::Entries,
                SectionNode::<ServiceErrorLog>::listed(
                    ServiceErrorEntriesSource::NAME,
                    |node, (), _config, clock| node.entries_section(clock.wall),
                ),
            )]),
            press_states: PressStates {
                current: |node, _input| match node.entries.get() {
                    Some(_) => PressOffer::Offered(()),
                    None => PressOffer::Unoffered,
                },
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::LeftClick,
                        does: TerminalCommand::JOURNAL_PRESS_HINT,
                        respond: |_node, (), _input, _config| {
                            GestureResponse::Sends(JournalIndicatorMessage::OpenJournal)
                        },
                    }],
                )]),
            },
        }
    }
}

impl ServiceErrorLog {
    fn alerting_presence(&self, now: SystemTime) -> Presence {
        NodeValue::from(&self.entries).presence(|entries| {
            service_errors_panel_visibility(&live_service_errors(entries, self.unit_scope, now))
        })
    }

    fn entries_section(&self, now: SystemTime) -> Section {
        self.entries.section(|entries| {
            service_errors_section(&live_service_errors(entries, self.unit_scope, now))
        })
    }

    fn status_look(&self, now: SystemTime) -> StatusLook {
        self.entries
            .get()
            .map_or_else(StatusLook::default, |entries| {
                service_errors_state(&live_service_errors(entries, self.unit_scope, now))
            })
    }

    fn badge(&self, now: SystemTime) -> ReadoutBadge {
        let Some(entries) = self.entries.get() else {
            return ReadoutBadge::Unbadged;
        };
        let live = live_service_errors(entries, self.unit_scope, now);
        match live.by_unit_oldest_first.len() {
            0 => ReadoutBadge::Unbadged,
            count => ReadoutBadge::Counted(count),
        }
    }
}

impl Display for ServiceErrorLog {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        JournalIndicatorKey::ServiceErrors.fmt(formatter)
    }
}

impl Index<ServiceErrorLogSection> for ServiceErrorLog {
    type Output = SectionNode<ServiceErrorLog>;

    fn index(&self, section: ServiceErrorLogSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ServiceErrorLog {
    type ChildKey = ServiceErrorLogSection;
    type Child = SectionNode<ServiceErrorLog>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ();
    type Message = JournalIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = ServiceErrorLogSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<JournalScopeGroup> for ServiceErrorLog {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, _input: (), clock: Clock) -> Presence {
        self.alerting_presence(clock.wall)
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::WarningCircle(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, JournalIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            self.state
                .indicator()
                .recovery
                .shown_look(self.status_look(clock.wall), clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, JournalIndicatorMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(&self.entries).view(config, |_entries| Space::new().into()),
        )
    }

    fn pinned_view<'node>(
        &'node self,
        input: (),
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, JournalIndicatorMessage> {
        badged(
            config,
            row![
                self.icon(input, config, clock),
                self.value(input, config, clock)
                    .joined(config.theme.spacing.item_gap)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
            self.badge(clock.wall),
            self.state
                .indicator()
                .recovery
                .shown_look(self.status_look(clock.wall), clock),
        )
    }

    fn gestures<'node>(
        &'node self,
        input: (),
        config: &'node Config,
    ) -> NodeGestures<'node, JournalIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }

    fn update(
        &mut self,
        message: JournalIndicatorMessage,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<JournalIndicatorMessage>> {
        match message {
            JournalIndicatorMessage::ServiceErrors(delivery) => {
                self.entries.receive(delivery, clock);
                match self.entries.get() {
                    Some(_) => {
                        let severity = self.status_look(clock.wall).severity;
                        self.state.indicator_mut().observed(severity, config, clock)
                    }
                    None => NodeAction::None,
                }
            }
            JournalIndicatorMessage::OpenJournal => match self.entries.get() {
                Some(entries) => TerminalCommand::journal(
                    config,
                    live_service_errors(entries, self.unit_scope, clock.wall).follow_log_args(),
                )
                .into(),
                None => NodeAction::None,
            },
            JournalIndicatorMessage::KernelMessages(_)
            | JournalIndicatorMessage::Coredumps(_)
            | JournalIndicatorMessage::OomKills(_) => NodeAction::None,
        }
    }

    fn subscription(
        &self,
        _input: (),
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<JournalIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => source_subscription(ServiceErrorEntriesSource)
                .map(JournalIndicatorMessage::ServiceErrors),
        }
    }
}
