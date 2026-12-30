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
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, SectionTable, headed_table,
        },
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
    systemd_units_journal::journal_kernel_errors::{
        KernelOccurrence, RepeatedKernelMessagesSource, live_kernel_occurrences,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::journal_scope_group::{JournalIndicatorMessage, JournalScopeGroup};
use crate::services_menu::journal_events_group::{MESSAGE_CAP, shown_while_alerting};

const HOVER_CARD_ROWS: usize = 15;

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

fn kernel_log_state(occurrences: &[KernelOccurrence]) -> StatusLook {
    StatusLook {
        severity: occurrences
            .iter()
            .map(|occurrence| occurrence.severity)
            .max()
            .unwrap_or_default(),
        ..StatusLook::default()
    }
}

fn kernel_log_panel_visibility(occurrences: &[KernelOccurrence]) -> Presence {
    shown_while_alerting(occurrences.iter().map(|occurrence| occurrence.severity))
}

fn kernel_log_section(occurrences: &[KernelOccurrence]) -> SectionBody {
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

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KernelLogSection {
    Entries,
}

pub struct KernelLog {
    pub state: ChildState,
    pub entries: LatestSourceValue<RepeatedKernelMessagesSource>,
    pub sections: BTreeMap<KernelLogSection, SectionNode<KernelLog>>,
    pub press_states: PressStates<KernelLog, ()>,
}

impl Default for KernelLog {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            entries: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                KernelLogSection::Entries,
                SectionNode::<KernelLog>::listed(
                    RepeatedKernelMessagesSource::NAME,
                    |node, (), _config, clock| node.entries_section(clock.wall),
                ),
            )]),
            press_states: PressStates {
                current: |_node, ()| PressOffer::Offered(()),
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

impl KernelLog {
    fn alerting_presence(&self, now: SystemTime) -> Presence {
        NodeValue::from(&self.entries)
            .presence(|entries| kernel_log_panel_visibility(&live_kernel_occurrences(entries, now)))
    }

    fn entries_section(&self, now: SystemTime) -> Section {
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
}

impl Display for KernelLog {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        JournalIndicatorKey::KernelLog.fmt(formatter)
    }
}

impl Index<KernelLogSection> for KernelLog {
    type Output = SectionNode<KernelLog>;

    fn index(&self, section: KernelLogSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for KernelLog {
    type ChildKey = KernelLogSection;
    type Child = SectionNode<KernelLog>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ();
    type Message = JournalIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = KernelLogSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<JournalScopeGroup> for KernelLog {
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
        Phosphor::LinuxLogo(Weight::Regular).into()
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
            JournalIndicatorMessage::KernelMessages(delivery) => {
                self.entries.receive(delivery, clock);
                match self.entries.get() {
                    Some(_) => {
                        let severity = self.status_look(clock.wall).severity;
                        self.state.indicator_mut().observed(severity, config, clock)
                    }
                    None => NodeAction::None,
                }
            }
            JournalIndicatorMessage::OpenJournal => {
                TerminalCommand::journal(config, KernelOccurrence::follow_log_args()).into()
            }
            JournalIndicatorMessage::ServiceErrors(_)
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
            Liveness::Open | Liveness::Shown => source_subscription(RepeatedKernelMessagesSource)
                .map(JournalIndicatorMessage::KernelMessages),
        }
    }
}
