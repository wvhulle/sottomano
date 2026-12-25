use std::{borrow::Cow, time::SystemTime};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{
    Alignment, Element, Subscription,
    alignment::Horizontal,
    widget::{Space, row},
};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, Liveness,
        NodeAction, NodeGesture, NodeGestures, NodeStateMessage, NodeValue, PanelItem, PanelNode,
        Presence,
    },
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::source_subscription, clock::Clock, terminal_command::TerminalCommand,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, headed_table,
            shown_hover_card::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::ValueCell,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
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

use crate::services_menu::journal_events_group::{
    MESSAGE_CAP, service_errors_in_scope, shown_while_alerting,
};

pub(super) const SERVICE_ERRORS_GLYPH: Phosphor = Phosphor::WarningCircle(Weight::Regular);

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

pub(super) fn live_service_errors(
    entries: &[ServiceErrorEntry],
    unit_scope: SystemdUnitScope,
    now: SystemTime,
) -> ServiceErrors {
    unexpired_events(&service_errors_in_scope(entries, unit_scope), now).collect()
}

pub(super) fn service_errors_state(errors: &ServiceErrors) -> StatusLook {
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

pub(super) fn service_errors_panel_visibility(errors: &ServiceErrors) -> Presence {
    shown_while_alerting(
        errors
            .by_unit_oldest_first
            .iter()
            .map(|unit_errors| unit_errors.severity),
    )
}

pub(super) fn service_errors_section(errors: &ServiceErrors) -> SectionBody {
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

#[derive(Clone, Copy)]
pub struct ServiceErrorsFromParent {
    pub now: SystemTime,
}

pub struct ServiceErrorLog {
    pub unit_scope: SystemdUnitScope,
    pub entries: LatestSourceValue<ServiceErrorEntriesSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum ServiceErrorLogMessage {
    Entries(Result<Vec<ServiceErrorEntry>, <ServiceErrorEntriesSource as Source>::SourceError>),
    OpenLog(TerminalCommand),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ServiceErrorLogMessage {
    fn from(message: NodeStateMessage) -> Self {
        ServiceErrorLogMessage::State(message)
    }
}

impl ServiceErrorLog {
    pub fn presence(&self, now: SystemTime) -> Presence {
        NodeValue::from(&self.entries).presence(|entries| {
            service_errors_panel_visibility(&live_service_errors(entries, self.unit_scope, now))
        })
    }

    pub fn section(&self, now: SystemTime) -> Section {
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

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, ServiceErrorLogMessage> {
        NodeValue::from(&self.entries).view(config, |_entries| Space::new().into())
    }
}

impl PanelNode for ServiceErrorLog {
    type Message = ServiceErrorLogMessage;
    type FromParent<'parent> = ServiceErrorsFromParent;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ServiceErrorLogMessage> {
        fn icon_view<'node>(
            config: &Config,
            look: StatusLook,
        ) -> Element<'node, ServiceErrorLogMessage> {
            status_glyph(
                SERVICE_ERRORS_GLYPH.into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = self
            .state
            .recovery
            .shown_look(self.status_look(from_parent.now), clock);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, look))
                        .value(self.value_view(config))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(badged(
                config,
                row![icon_view(config, look), self.value_view(config)]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
                self.badge(from_parent.now),
                look,
            ))
            .pressed_by(self.gestures(config, from_parent))
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn gestures<'node>(
        &'node self,
        config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, ServiceErrorLogMessage> {
        NodeGestures {
            gestures: self
                .entries
                .get()
                .into_iter()
                .map(|entries| NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: Cow::Borrowed(TerminalCommand::JOURNAL_PRESS_HINT),
                    response: GestureResponse::Sends(ServiceErrorLogMessage::OpenLog(
                        TerminalCommand::journal(
                            config,
                            live_service_errors(entries, self.unit_scope, from_parent.now)
                                .follow_log_args(),
                        ),
                    )),
                })
                .collect(),
        }
    }

    fn update(
        &mut self,
        message: ServiceErrorLogMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ServiceErrorLogMessage> {
        match message {
            ServiceErrorLogMessage::Entries(delivery) => {
                self.entries.receive(delivery, clock);
                let Some(entries) = self.entries.get() else {
                    return NodeAction::None;
                };
                let now = clock.wall;
                let alert = NodeAlert::from(service_errors_state(&live_service_errors(
                    entries,
                    self.unit_scope,
                    now,
                )));
                self.state
                    .raised(&alert, &self.name(), config, clock, parent_state)
            }
            ServiceErrorLogMessage::OpenLog(terminal) => terminal.into(),
            ServiceErrorLogMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<ServiceErrorLogMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => {
                source_subscription(ServiceErrorEntriesSource).map(ServiceErrorLogMessage::Entries)
            }
        }
    }
}

impl CardedNode for ServiceErrorLog {
    fn name(&self) -> NodeName {
        NodeName::fixed(ServiceErrorEntriesSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card([self.section(clock.wall)])
    }
}
