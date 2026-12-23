use std::{borrow::Cow, sync::Arc, time::SystemTime};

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
        background_work::pushed_subscription, clock::Clock, terminal_command::TerminalCommand,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, SectionTable, headed_table,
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
    systemd_units_journal::{
        SystemdUnitScope,
        journal_kernel_errors::{
            KernelOccurrence, RepeatedKernelMessage, RepeatedKernelMessagesSource,
            live_kernel_occurrences,
        },
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::services_menu::{
    journal_events_group::{MESSAGE_CAP, shown_while_alerting},
    snapshot_presence,
};

const HOVER_CARD_ROWS: usize = 15;

pub(super) const KERNEL_LOG_GLYPH: Phosphor = Phosphor::LinuxLogo(Weight::Regular);

fn kernel_occurrence_table_row(kernel_occurrence: &KernelOccurrence) -> TableRecord<2> {
    let message: String = kernel_occurrence
        .message
        .chars()
        .take(MESSAGE_CAP)
        .collect();
    let at = ValueCell::Time {
        at: kernel_occurrence.latest.into(),
        format: LocalizedTimeFormat::TimeOfDay,
    };
    TableRecord::with_cells(
        at,
        [
            ValueCell::Hint(kernel_occurrence.count.to_string()),
            message.into(),
        ],
    )
    .level(kernel_occurrence.severity)
}

pub(super) fn kernel_log_state(occurrences: &[KernelOccurrence]) -> StatusLook {
    StatusLook {
        severity: occurrences
            .iter()
            .map(|occurrence| occurrence.severity)
            .max()
            .unwrap_or_default(),
        ..StatusLook::default()
    }
}

pub(super) fn kernel_log_panel_visibility(occurrences: &[KernelOccurrence]) -> Presence {
    shown_while_alerting(occurrences.iter().map(|occurrence| occurrence.severity))
}

pub(super) fn kernel_log_section(occurrences: &[KernelOccurrence]) -> SectionBody {
    if occurrences.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no kernel warnings in the last hour".into()),
        };
    }
    SectionBody {
        caption: Caption::Captioned(
            "Kernel messages at warning or worse in the last hour, repeats merged.".into(),
        ),
        content: SectionContent::Table(kernel_message_table(occurrences)),
    }
}

fn kernel_message_table(occurrences: &[KernelOccurrence]) -> SectionTable {
    let hidden_notice = occurrences
        .len()
        .checked_sub(HOVER_CARD_ROWS)
        .filter(|hidden| *hidden > 0)
        .map(|hidden| {
            TableRecord::with_cells(
                "",
                [
                    ValueCell::Blank,
                    format!("{hidden} earlier not shown").into(),
                ],
            )
        });
    headed_table(
        [
            ColumnHeading::titled("Count"),
            ColumnHeading::titled("Message").align_x(Horizontal::Left),
        ],
        hidden_notice.into_iter().chain(
            occurrences
                .iter()
                .rev()
                .take(HOVER_CARD_ROWS)
                .rev()
                .map(kernel_occurrence_table_row),
        ),
    )
}

pub struct KernelLog {
    pub unit_scope: SystemdUnitScope,
    pub entries: LatestSourceValue<RepeatedKernelMessagesSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum KernelLogMessage {
    Entries(
        Result<
            Arc<Vec<RepeatedKernelMessage>>,
            <RepeatedKernelMessagesSource as Source>::SourceError,
        >,
    ),
    OpenLog(TerminalCommand),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for KernelLogMessage {
    fn from(message: NodeStateMessage) -> Self {
        KernelLogMessage::State(message)
    }
}

impl KernelLog {
    pub fn presence(&self, now: SystemTime) -> Presence {
        snapshot_presence(&self.entries, |entries| {
            kernel_log_panel_visibility(&live_kernel_occurrences(entries, now))
        })
    }

    pub fn section(&self, now: SystemTime) -> Section {
        self.entries
            .section(|entries| kernel_log_section(&live_kernel_occurrences(entries, now)))
    }

    fn status_look(&self, now: SystemTime) -> StatusLook {
        self.entries
            .get()
            .map_or_else(StatusLook::default, |entries| {
                kernel_log_state(&live_kernel_occurrences(entries, now))
            })
    }

    fn badge(&self, now: SystemTime) -> ReadoutBadge {
        let Some(entries) = self.entries.get() else {
            return ReadoutBadge::Unbadged;
        };
        let live = live_kernel_occurrences(entries, now);
        match live
            .iter()
            .filter(|occurrence| occurrence.severity >= Severity::Warning)
            .count()
        {
            0 => ReadoutBadge::Unbadged,
            count => ReadoutBadge::Counted(count),
        }
    }

    fn value_view<'node>(&'node self, config: &'node Config) -> Element<'node, KernelLogMessage> {
        NodeValue::from(&self.entries).view(config, |_entries| Space::new().into())
    }
}

impl PanelNode for KernelLog {
    type Message = KernelLogMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, KernelLogMessage> {
        fn icon_view<'node>(config: &Config, look: StatusLook) -> Element<'node, KernelLogMessage> {
            status_glyph(
                KERNEL_LOG_GLYPH.into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = self.status_look(clock.wall);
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
    ) -> NodeGestures<'node, KernelLogMessage> {
        let journal_args = Some(KernelOccurrence::follow_log_args());
        NodeGestures {
            gestures: journal_args
                .into_iter()
                .map(|journalctl_args| NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: Cow::Borrowed(TerminalCommand::JOURNAL_PRESS_HINT),
                    response: GestureResponse::Sends(KernelLogMessage::OpenLog(
                        TerminalCommand::journal(config, journalctl_args),
                    )),
                })
                .collect(),
        }
    }

    fn update(
        &mut self,
        message: KernelLogMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<KernelLogMessage> {
        match message {
            KernelLogMessage::Entries(delivery) => {
                self.entries.receive_pushed(delivery);
                let Some(entries) = self.entries.get() else {
                    return NodeAction::None;
                };
                let now = clock.wall;
                let alert =
                    NodeAlert::from(kernel_log_state(&live_kernel_occurrences(entries, now)));
                self.state
                    .raised(&alert, &self.name(), config, clock, parent_state)
            }
            KernelLogMessage::OpenLog(terminal) => terminal.into(),
            KernelLogMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<KernelLogMessage> {
        match (self.unit_scope, self.state.liveness(parent_state)) {
            (SystemdUnitScope::UserSession, _)
            | (SystemdUnitScope::SystemWide, Liveness::Closed) => Subscription::none(),
            (SystemdUnitScope::SystemWide, Liveness::Open | Liveness::Shown) => {
                pushed_subscription(RepeatedKernelMessagesSource).map(KernelLogMessage::Entries)
            }
        }
    }
}

impl CardedNode for KernelLog {
    fn name(&self) -> NodeName {
        NodeName::fixed("Kernel log")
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
