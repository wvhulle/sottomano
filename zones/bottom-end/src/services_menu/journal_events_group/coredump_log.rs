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
        journal_coredumps::{CoredumpEntriesSource, CoredumpEntry, CoredumpOwner},
    },
};
use sottomano_toml_config::Config;

use crate::services_menu::journal_events_group::{coredumps_in_scope, shown_while_alerting};

fn coredump_entry_table_row(coredump_entry: &CoredumpEntry) -> TableRecord<4> {
    TableRecord::with_cells(
        ValueCell::Time {
            at: coredump_entry.at.into(),
            format: LocalizedTimeFormat::TimeOfDay,
        },
        [
            coredump_entry.command.clone().into(),
            coredump_entry.signal.to_string().into(),
            coredump_entry.pid.to_string().into(),
            match &coredump_entry.unit {
                CoredumpOwner::Unit(unit) => unit.name().into(),
                CoredumpOwner::OutsideUnits => ValueCell::Blank,
            },
        ],
    )
    .level(coredump_entry.severity)
}

pub(super) const COREDUMP_LOG_GLYPH: Phosphor = Phosphor::Bug(Weight::Regular);

pub(super) fn live_coredumps(
    entries: &[CoredumpEntry],
    unit_scope: SystemdUnitScope,
    now: SystemTime,
) -> Vec<CoredumpEntry> {
    unexpired_events(&coredumps_in_scope(entries, unit_scope), now)
        .cloned()
        .collect()
}

pub(super) fn coredump_log_state(entries: &[CoredumpEntry]) -> StatusLook {
    StatusLook {
        severity: entries
            .iter()
            .map(|entry| entry.severity)
            .max()
            .unwrap_or_default(),
        ..StatusLook::default()
    }
}

pub(super) fn coredump_log_panel_visibility(entries: &[CoredumpEntry]) -> Presence {
    shown_while_alerting(entries.iter().map(|entry| entry.severity))
}

pub(super) fn coredump_log_section(entries: &[CoredumpEntry]) -> SectionBody {
    if entries.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no crashes in the last hour".into()),
        };
    }
    SectionBody {
        caption: Caption::Captioned(
            "Programs that crashed in the last hour, as recorded by systemd-coredump.".into(),
        ),
        content: SectionContent::Table(headed_table(
            [
                ColumnHeading::titled("Process").align_x(Horizontal::Left),
                ColumnHeading::titled("Signal").align_x(Horizontal::Left),
                ColumnHeading::titled("PID"),
                ColumnHeading::titled("Unit").align_x(Horizontal::Left),
            ],
            entries.iter().map(coredump_entry_table_row),
        )),
    }
}

pub struct CoredumpLog {
    pub unit_scope: SystemdUnitScope,
    pub entries: LatestSourceValue<CoredumpEntriesSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum CoredumpLogMessage {
    Entries(Result<Vec<CoredumpEntry>, <CoredumpEntriesSource as Source>::SourceError>),
    OpenLog(TerminalCommand),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CoredumpLogMessage {
    fn from(message: NodeStateMessage) -> Self {
        CoredumpLogMessage::State(message)
    }
}

impl CoredumpLog {
    pub fn presence(&self, now: SystemTime) -> Presence {
        NodeValue::from(&self.entries).presence(|entries| {
            coredump_log_panel_visibility(&live_coredumps(entries, self.unit_scope, now))
        })
    }

    pub fn section(&self, now: SystemTime) -> Section {
        self.entries
            .section(|entries| coredump_log_section(&live_coredumps(entries, self.unit_scope, now)))
    }

    fn status_look(&self, now: SystemTime) -> StatusLook {
        self.entries
            .get()
            .map_or_else(StatusLook::default, |entries| {
                coredump_log_state(&live_coredumps(entries, self.unit_scope, now))
            })
    }

    fn badge(&self, now: SystemTime) -> ReadoutBadge {
        let Some(entries) = self.entries.get() else {
            return ReadoutBadge::Unbadged;
        };
        let live = live_coredumps(entries, self.unit_scope, now);
        match live.len() {
            0 => ReadoutBadge::Unbadged,
            count => ReadoutBadge::Counted(count),
        }
    }

    fn value_view<'node>(&'node self, config: &'node Config) -> Element<'node, CoredumpLogMessage> {
        NodeValue::from(&self.entries).view(config, |_entries| Space::new().into())
    }
}

impl PanelNode for CoredumpLog {
    type Message = CoredumpLogMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CoredumpLogMessage> {
        fn icon_view<'node>(
            config: &Config,
            look: StatusLook,
        ) -> Element<'node, CoredumpLogMessage> {
            status_glyph(
                COREDUMP_LOG_GLYPH.into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = self
            .state
            .recovery
            .shown_look(self.status_look(clock.wall), clock);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, ())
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
                self.badge(clock.wall),
                look,
            ))
            .pressed_by(self.gestures(config, ()))
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn gestures<'node>(
        &'node self,
        config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, CoredumpLogMessage> {
        let journal_args = Some(CoredumpEntry::follow_log_args());
        NodeGestures {
            gestures: journal_args
                .into_iter()
                .map(|journalctl_args| NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: Cow::Borrowed(TerminalCommand::JOURNAL_PRESS_HINT),
                    response: GestureResponse::Sends(CoredumpLogMessage::OpenLog(
                        TerminalCommand::journal(config, journalctl_args),
                    )),
                })
                .collect(),
        }
    }

    fn update(
        &mut self,
        message: CoredumpLogMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CoredumpLogMessage> {
        match message {
            CoredumpLogMessage::Entries(delivery) => {
                self.entries.receive(delivery, clock);
                let Some(entries) = self.entries.get() else {
                    return NodeAction::None;
                };
                let now = clock.wall;
                let alert = NodeAlert::from(coredump_log_state(&live_coredumps(
                    entries,
                    self.unit_scope,
                    now,
                )));
                self.state
                    .raised(&alert, &self.name(), config, clock, parent_state)
            }
            CoredumpLogMessage::OpenLog(terminal) => terminal.into(),
            CoredumpLogMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<CoredumpLogMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => {
                source_subscription(CoredumpEntriesSource).map(CoredumpLogMessage::Entries)
            }
        }
    }
}

impl CardedNode for CoredumpLog {
    fn name(&self) -> NodeName {
        NodeName::fixed("Coredumps")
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
