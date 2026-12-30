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
        journal_oom_kills::{OomKillEntriesSource, OomKillEntry, OomKiller},
    },
};
use sottomano_toml_config::Config;

use super::journal_scope_group::{JournalIndicatorMessage, JournalScopeGroup};
use crate::services_menu::journal_events_group::{oom_kills_in_scope, shown_while_alerting};

fn oom_kill_entry_table_row(oom_kill_entry: &OomKillEntry) -> TableRecord<2> {
    let killer = match oom_kill_entry.killer {
        OomKiller::Kernel => "kernel",
        OomKiller::Oomd => "systemd-oomd",
    };
    TableRecord::with_cells(
        ValueCell::Time {
            at: oom_kill_entry.at.into(),
            format: LocalizedTimeFormat::TimeOfDay,
        },
        [oom_kill_entry.unit.name().into(), killer.into()],
    )
    .level(oom_kill_entry.severity)
}

fn live_oom_kills(
    entries: &[OomKillEntry],
    unit_scope: SystemdUnitScope,
    now: SystemTime,
) -> Vec<OomKillEntry> {
    unexpired_events(&oom_kills_in_scope(entries, unit_scope), now)
        .cloned()
        .collect()
}

fn oom_kill_log_state(entries: &[OomKillEntry]) -> StatusLook {
    StatusLook {
        severity: entries
            .iter()
            .map(|entry| entry.severity)
            .max()
            .unwrap_or_default(),
        ..StatusLook::default()
    }
}

fn oom_kill_log_panel_visibility(entries: &[OomKillEntry]) -> Presence {
    shown_while_alerting(entries.iter().map(|entry| entry.severity))
}

fn oom_kill_log_section(entries: &[OomKillEntry]) -> SectionBody {
    if entries.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no processes killed for memory".into()),
        };
    }
    SectionBody {
        caption: Caption::Captioned(
            "Units whose processes were killed for lack of memory in the last hour.".into(),
        ),
        content: SectionContent::Table(headed_table(
            [
                ColumnHeading::titled("Unit").align_x(Horizontal::Left),
                ColumnHeading::titled("Killed by").align_x(Horizontal::Left),
            ],
            entries.iter().map(oom_kill_entry_table_row),
        )),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OomKillLogSection {
    Entries,
}

pub struct OomKillLog {
    pub state: ChildState,
    pub unit_scope: SystemdUnitScope,
    pub entries: LatestSourceValue<OomKillEntriesSource>,
    pub sections: BTreeMap<OomKillLogSection, SectionNode<OomKillLog>>,
    pub press_states: PressStates<OomKillLog, ()>,
}

impl From<SystemdUnitScope> for OomKillLog {
    fn from(unit_scope: SystemdUnitScope) -> Self {
        Self {
            state: ChildState::default(),
            unit_scope,
            entries: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                OomKillLogSection::Entries,
                SectionNode::<OomKillLog>::listed(
                    OomKillEntriesSource::NAME,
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

impl OomKillLog {
    fn alerting_presence(&self, now: SystemTime) -> Presence {
        NodeValue::from(&self.entries).presence(|entries| {
            oom_kill_log_panel_visibility(&live_oom_kills(entries, self.unit_scope, now))
        })
    }

    fn entries_section(&self, now: SystemTime) -> Section {
        self.entries
            .section(|entries| oom_kill_log_section(&live_oom_kills(entries, self.unit_scope, now)))
    }

    fn status_look(&self, now: SystemTime) -> StatusLook {
        self.entries
            .get()
            .map_or_else(StatusLook::default, |entries| {
                oom_kill_log_state(&live_oom_kills(entries, self.unit_scope, now))
            })
    }

    fn badge(&self, now: SystemTime) -> ReadoutBadge {
        let Some(entries) = self.entries.get() else {
            return ReadoutBadge::Unbadged;
        };
        let live = live_oom_kills(entries, self.unit_scope, now);
        match live.len() {
            0 => ReadoutBadge::Unbadged,
            count => ReadoutBadge::Counted(count),
        }
    }
}

impl Display for OomKillLog {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        JournalIndicatorKey::OomKills.fmt(formatter)
    }
}

impl Index<OomKillLogSection> for OomKillLog {
    type Output = SectionNode<OomKillLog>;

    fn index(&self, section: OomKillLogSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for OomKillLog {
    type ChildKey = OomKillLogSection;
    type Child = SectionNode<OomKillLog>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ();
    type Message = JournalIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = OomKillLogSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<JournalScopeGroup> for OomKillLog {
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
        Phosphor::Memory(Weight::Regular).into()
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
            JournalIndicatorMessage::OomKills(delivery) => {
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
                TerminalCommand::journal(config, OomKillEntry::follow_log_args()).into()
            }
            JournalIndicatorMessage::KernelMessages(_)
            | JournalIndicatorMessage::ServiceErrors(_)
            | JournalIndicatorMessage::Coredumps(_) => NodeAction::None,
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
            Liveness::Open | Liveness::Shown => {
                source_subscription(OomKillEntriesSource).map(JournalIndicatorMessage::OomKills)
            }
        }
    }
}
