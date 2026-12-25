use std::{borrow::Cow, cmp::Reverse};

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
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GestureResponse, GroupState, Liveness, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence,
        ToastingState,
    },
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{copy_to_clipboard, logged_failure_task, source_subscription},
        clock::Clock,
        terminal_command::TerminalCommand,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, SectionTable, headed_table,
            shown_hover_card::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::ValueCell,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::{
        alert_recovery::ShownLook, engaged_looks::status_glyph, menu_row_metrics::menu_metrics,
        status_look::StatusLook,
    },
};
use sottomano_system_commands::systemd_units_journal::systemd_unit_restarts::restart_failed_unit;
use sottomano_system_readings::{
    Source,
    system_protocol_clients::dbus_desktop_buses::ScopeBus,
    systemd_units_journal::{
        SystemdUnitScope, UnitStateChange,
        failed_units::{
            FailedUnitInfo, FailedUnitRestart, FailedUnits, FailedUnitsSource, ServiceEnding,
            UNIT_FAILURE_PRIORITY,
        },
    },
};
use sottomano_toml_config::{Config, severity::Crossing};

use super::failed_unit_toasts::{failed_units_alert, service_outcome_reason};

pub(super) const TOLERATED_FAILED_UNITS: usize = 0;

pub(super) fn failed_units_name(failed: &FailedUnits) -> Cow<'static, str> {
    Cow::Borrowed(match failed.scope {
        SystemdUnitScope::UserSession => "Failed user units",
        SystemdUnitScope::SystemWide => "Failed system units",
    })
}

pub(super) fn failed_units_state() -> StatusLook {
    StatusLook {
        severity: UNIT_FAILURE_PRIORITY.severity(),
        ..StatusLook::default()
    }
}

pub(super) fn failed_units_section(failed: &FailedUnits) -> SectionBody {
    if failed.units.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no failed units".into()),
        };
    }
    SectionBody {
        caption: Caption::Captioned(
            "Units in the failed state now; each toasts until it recovers.".into(),
        ),
        content: SectionContent::Table(failed_unit_table(&failed.units)),
    }
}

fn failed_unit_table(units: &[FailedUnitInfo]) -> SectionTable {
    let mut newest_first = units.to_vec();
    newest_first.sort_by_key(|unit| Reverse(unit.at));
    headed_table(
        [
            ColumnHeading::titled("Reason").align_x(Horizontal::Left),
            ColumnHeading::titled("Failed"),
        ],
        newest_first.iter().map(failed_unit_info_table_row),
    )
}

fn failed_unit_info_table_row(failed_unit_info: &FailedUnitInfo) -> TableRecord<2> {
    let reason = match &failed_unit_info.ending {
        ServiceEnding::Unreported => ValueCell::Blank,
        ServiceEnding::Ended(outcome) | ServiceEnding::CoreDumped { outcome, .. } => {
            service_outcome_reason(outcome).into()
        }
    };
    let failed = match failed_unit_info.at {
        UnitStateChange::At(at) => ValueCell::Time {
            at: at.into(),
            format: LocalizedTimeFormat::DateAndTime,
        },
        UnitStateChange::Unrecorded => ValueCell::Blank,
    };
    TableRecord::with_cells(failed_unit_info.name.clone(), [reason, failed])
        .level(UNIT_FAILURE_PRIORITY.severity())
}

pub struct FailedUnitsRow {
    pub scope: SystemdUnitScope,
    pub failed: LatestSourceValue<FailedUnitsSource>,
    pub state: ToastingState,
    pub scope_bus: BusLink<ScopeBus>,
}

#[derive(Debug, Clone)]
pub enum FailedUnitsMessage {
    Failed(Result<FailedUnits, <FailedUnitsSource as Source>::SourceError>),
    OpenLog(TerminalCommand),
    RestartFailedUnit(FailedUnitRestart),
    InspectCoredump(TerminalCommand),
    CopyToClipboard(String),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for FailedUnitsMessage {
    fn from(message: NodeStateMessage) -> Self {
        FailedUnitsMessage::State(message)
    }
}

impl FailedUnitsRow {
    pub fn presence(&self) -> Presence {
        match NodeValue::from(&self.failed) {
            NodeValue::Fresh(failed) | NodeValue::Stale(failed)
                if Crossing::Above.past(&failed.units.len(), &TOLERATED_FAILED_UNITS) =>
            {
                Presence::Listed
            }
            NodeValue::Fresh(_) | NodeValue::Stale(_) => Presence::Unlisted,
            NodeValue::Missing(cause) => cause.presence(),
        }
    }

    fn badge(&self) -> ReadoutBadge {
        match self.failed.get().map_or(0, |failed| failed.units.len()) {
            0 => ReadoutBadge::Unbadged,
            count => ReadoutBadge::Counted(count),
        }
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        look: ShownLook,
    ) -> Element<'node, FailedUnitsMessage> {
        status_glyph(
            match self.scope {
                SystemdUnitScope::UserSession => Phosphor::User(Weight::Regular),
                SystemdUnitScope::SystemWide => Phosphor::HardDrives(Weight::Regular),
            }
            .into(),
            look,
            config.theme.font.icon_size_px,
        )
    }

    fn status_look(&self) -> StatusLook {
        match self.failed.get() {
            Some(failed) if Crossing::Above.past(&failed.units.len(), &TOLERATED_FAILED_UNITS) => {
                failed_units_state()
            }
            Some(_) | None => StatusLook::default(),
        }
    }

    fn value_view<'node>(&'node self, config: &'node Config) -> Element<'node, FailedUnitsMessage> {
        NodeValue::from(&self.failed).view(config, |_failed| Space::new().into())
    }
}

impl PanelNode for FailedUnitsRow {
    type Message = FailedUnitsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, FailedUnitsMessage> {
        let look = self
            .state
            .indicator
            .recovery
            .shown_look(self.status_look(), clock);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, ())
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config, look))
                        .value(self.value_view(config))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(badged(
                config,
                row![self.icon_view(config, look), self.value_view(config)]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
                self.badge(),
                look,
            ))
            .pressed_by(self.gestures(config, ()))
            .view(&self.state.indicator, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn gestures<'node>(
        &'node self,
        config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, FailedUnitsMessage> {
        NodeGestures {
            gestures: self
                .failed
                .get()
                .into_iter()
                .map(|failed| NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: Cow::Borrowed(TerminalCommand::JOURNAL_PRESS_HINT),
                    response: GestureResponse::Sends(FailedUnitsMessage::OpenLog(
                        TerminalCommand::journal(config, failed.follow_log_args()),
                    )),
                })
                .collect(),
        }
    }

    fn update(
        &mut self,
        message: FailedUnitsMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<FailedUnitsMessage> {
        match message {
            FailedUnitsMessage::Failed(delivery) => {
                self.failed.receive(delivery, clock);
                let Some(failed) = self.failed.get() else {
                    return NodeAction::None;
                };
                self.state.raised(
                    &failed_units_alert(failed, config, clock),
                    &self.name(),
                    config,
                    clock,
                    parent_state,
                )
            }
            FailedUnitsMessage::OpenLog(command) | FailedUnitsMessage::InspectCoredump(command) => {
                command.into()
            }
            FailedUnitsMessage::RestartFailedUnit(restart) => {
                let BusLink::Connected(scope_bus) = &self.scope_bus else {
                    return NodeAction::None;
                };
                logged_failure_task(
                    format!("systemd: restarting {}", restart.unit),
                    restart_failed_unit(scope_bus.clone(), restart),
                )
                .into()
            }
            FailedUnitsMessage::CopyToClipboard(copied) => copy_to_clipboard(copied).into(),
            FailedUnitsMessage::State(message) => {
                self.scope_bus.adopt_for_scope(self.scope, &message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<FailedUnitsMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .scope_bus
                .subscription(|bus| {
                    source_subscription(FailedUnitsSource {
                        scope_bus: bus,
                        systemd_unit_scope: self.scope,
                    })
                })
                .map(FailedUnitsMessage::Failed),
        }
    }
}

impl CardedNode for FailedUnitsRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(match self.scope {
            SystemdUnitScope::UserSession => "Failed user units",
            SystemdUnitScope::SystemWide => "Failed system units",
        })
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = { self.failed.section(failed_units_section) };
        self.gestures(config, from_parent).hover_card([sections])
    }
}
