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
        journal_oom_kills::{OomKillEntriesSource, OomKillEntry, OomKiller},
    },
};
use sottomano_toml_config::Config;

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

pub(super) const OOM_KILL_LOG_GLYPH: Phosphor = Phosphor::Memory(Weight::Regular);

pub(super) fn live_oom_kills(
    entries: &[OomKillEntry],
    unit_scope: SystemdUnitScope,
    now: SystemTime,
) -> Vec<OomKillEntry> {
    unexpired_events(&oom_kills_in_scope(entries, unit_scope), now)
        .cloned()
        .collect()
}

pub(super) fn oom_kill_log_state(entries: &[OomKillEntry]) -> StatusLook {
    StatusLook {
        severity: entries
            .iter()
            .map(|entry| entry.severity)
            .max()
            .unwrap_or_default(),
        ..StatusLook::default()
    }
}

pub(super) fn oom_kill_log_panel_visibility(entries: &[OomKillEntry]) -> Presence {
    shown_while_alerting(entries.iter().map(|entry| entry.severity))
}

pub(super) fn oom_kill_log_section(entries: &[OomKillEntry]) -> SectionBody {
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

pub struct OomKillLog {
    pub unit_scope: SystemdUnitScope,
    pub entries: LatestSourceValue<OomKillEntriesSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum OomKillLogMessage {
    Entries(Result<Vec<OomKillEntry>, <OomKillEntriesSource as Source>::SourceError>),
    OpenLog(TerminalCommand),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for OomKillLogMessage {
    fn from(message: NodeStateMessage) -> Self {
        OomKillLogMessage::State(message)
    }
}

impl OomKillLog {
    pub fn presence(&self, now: SystemTime) -> Presence {
        NodeValue::from(&self.entries).presence(|entries| {
            oom_kill_log_panel_visibility(&live_oom_kills(entries, self.unit_scope, now))
        })
    }

    pub fn section(&self, now: SystemTime) -> Section {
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

    fn value_view<'node>(&'node self, config: &'node Config) -> Element<'node, OomKillLogMessage> {
        NodeValue::from(&self.entries).view(config, |_entries| Space::new().into())
    }
}

impl PanelNode for OomKillLog {
    type Message = OomKillLogMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, OomKillLogMessage> {
        fn icon_view<'node>(
            config: &Config,
            look: StatusLook,
        ) -> Element<'node, OomKillLogMessage> {
            status_glyph(
                OOM_KILL_LOG_GLYPH.into(),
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
    ) -> NodeGestures<'node, OomKillLogMessage> {
        let journal_args = Some(OomKillEntry::follow_log_args());
        NodeGestures {
            gestures: journal_args
                .into_iter()
                .map(|journalctl_args| NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: Cow::Borrowed(TerminalCommand::JOURNAL_PRESS_HINT),
                    response: GestureResponse::Sends(OomKillLogMessage::OpenLog(
                        TerminalCommand::journal(config, journalctl_args),
                    )),
                })
                .collect(),
        }
    }

    fn update(
        &mut self,
        message: OomKillLogMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<OomKillLogMessage> {
        match message {
            OomKillLogMessage::Entries(delivery) => {
                self.entries.receive(delivery, clock);
                let Some(entries) = self.entries.get() else {
                    return NodeAction::None;
                };
                let now = clock.wall;
                let alert = NodeAlert::from(oom_kill_log_state(&live_oom_kills(
                    entries,
                    self.unit_scope,
                    now,
                )));
                self.state
                    .raised(&alert, &self.name(), config, clock, parent_state)
            }
            OomKillLogMessage::OpenLog(terminal) => terminal.into(),
            OomKillLogMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<OomKillLogMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => {
                source_subscription(OomKillEntriesSource).map(OomKillLogMessage::Entries)
            }
        }
    }
}

impl CardedNode for OomKillLog {
    fn name(&self) -> NodeName {
        NodeName::fixed("OOM kills")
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
