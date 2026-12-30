use std::{
    cmp::Reverse,
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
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
        BusLink, ChildEvent, ChildState, GestureResponse, IndicatorNode, Liveness, NodeAction,
        NodeGestures, NodeValue, Presence, PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
    },
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{copy_to_clipboard, logged_failure_task, source_subscription},
        clock::Clock,
        terminal_command::TerminalCommand,
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, SectionTable, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::ValueCell,
    },
    indicator_keys::systemd_indicators::SystemdIndicatorKey,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_commands::systemd_units_journal::systemd_unit_restarts::restart_failed_unit;
use sottomano_system_readings::{
    Source,
    systemd_units_journal::{
        SystemdUnitScope, UnitStateChange,
        failed_units::{
            FailedUnitInfo, FailedUnits, FailedUnitsSource, ServiceEnding, UNIT_FAILURE_PRIORITY,
        },
    },
};
use sottomano_toml_config::{Config, severity::Crossing};

use super::{
    SystemdIndicatorMessage, SystemdInput, SystemdManagerGroup,
    failed_unit_toasts::{failed_units_alert, service_outcome_reason},
};

pub(super) const TOLERATED_FAILED_UNITS: usize = 0;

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

pub(super) const fn failed_units_key(scope: SystemdUnitScope) -> SystemdIndicatorKey {
    match scope {
        SystemdUnitScope::UserSession => SystemdIndicatorKey::FailedUserUnits,
        SystemdUnitScope::SystemWide => SystemdIndicatorKey::FailedSystemUnits,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FailedUnitsIndicatorSection {
    Units,
}

pub struct FailedUnitsIndicator {
    pub state: ChildState,
    pub scope: SystemdUnitScope,
    pub failed: LatestSourceValue<FailedUnitsSource>,
    pub sections: BTreeMap<FailedUnitsIndicatorSection, SectionNode<FailedUnitsIndicator>>,
    pub press_states: PressStates<FailedUnitsIndicator, ()>,
}

impl From<SystemdUnitScope> for FailedUnitsIndicator {
    fn from(scope: SystemdUnitScope) -> Self {
        Self {
            state: ChildState::default(),
            scope,
            failed: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                FailedUnitsIndicatorSection::Units,
                SectionNode::<FailedUnitsIndicator>::listed(
                    FailedUnitsSource::NAME,
                    |node, _input, _config, _clock| node.failed.section(failed_units_section),
                ),
            )]),

            press_states: PressStates {
                current: |node, _input| match node.failed.get() {
                    Some(_) => PressOffer::Offered(()),
                    None => PressOffer::Unoffered,
                },
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::LeftClick,
                        does: TerminalCommand::JOURNAL_PRESS_HINT,
                        respond: |_node, (), _input, _config| {
                            GestureResponse::Sends(SystemdIndicatorMessage::OpenJournal)
                        },
                    }],
                )]),
            },
        }
    }
}

impl FailedUnitsIndicator {
    fn unit_count(&self) -> usize {
        self.failed
            .get()
            .map_or(0, |failed_units| failed_units.units.len())
    }

    fn status_look(&self) -> StatusLook {
        if Crossing::Above.past(&self.unit_count(), &TOLERATED_FAILED_UNITS) {
            failed_units_state()
        } else {
            StatusLook::default()
        }
    }

    fn badge(&self) -> ReadoutBadge {
        match self.unit_count() {
            0 => ReadoutBadge::Unbadged,
            count => ReadoutBadge::Counted(count),
        }
    }
}

impl Display for FailedUnitsIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        failed_units_key(self.scope).fmt(formatter)
    }
}

impl Index<FailedUnitsIndicatorSection> for FailedUnitsIndicator {
    type Output = SectionNode<FailedUnitsIndicator>;

    fn index(&self, section: FailedUnitsIndicatorSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for FailedUnitsIndicator {
    type ChildKey = FailedUnitsIndicatorSection;
    type Child = SectionNode<FailedUnitsIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = SystemdInput<'parent>;
    type Message = SystemdIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = FailedUnitsIndicatorSection> {
        self.sections.keys().copied()
    }
}

impl FailedUnitsIndicator {
    const fn scope_glyph(&self) -> Phosphor {
        match self.scope {
            SystemdUnitScope::UserSession => Phosphor::User(Weight::Regular),
            SystemdUnitScope::SystemWide => Phosphor::HardDrives(Weight::Regular),
        }
    }
}

impl IndicatorNode<SystemdManagerGroup> for FailedUnitsIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, _input: SystemdInput<'_>, _clock: Clock) -> Presence {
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

    fn node_glyph(&self) -> IconGlyph {
        self.scope_glyph().into()
    }

    fn icon<'node>(
        &'node self,
        _input: SystemdInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, SystemdIndicatorMessage> {
        status_glyph(
            self.scope_glyph().into(),
            self.state
                .indicator()
                .recovery
                .shown_look(self.status_look(), clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        _input: SystemdInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, SystemdIndicatorMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(&self.failed).view(config, |_failed_units| Space::new().into()),
        )
    }

    fn pinned_view<'node>(
        &'node self,
        input: SystemdInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, SystemdIndicatorMessage> {
        let look = self
            .state
            .indicator()
            .recovery
            .shown_look(self.status_look(), clock);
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
            self.badge(),
            look,
        )
    }

    fn gestures<'node>(
        &'node self,
        input: SystemdInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, SystemdIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }

    fn update(
        &mut self,
        message: SystemdIndicatorMessage,
        input: SystemdInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<SystemdIndicatorMessage>> {
        match message {
            SystemdIndicatorMessage::Failed(delivery) => {
                self.failed.receive(delivery, clock);
                match self.failed.get() {
                    Some(failed_units) => self.state.raised(
                        failed_units_alert(failed_units, config, clock),
                        self.to_string(),
                        config,
                        clock,
                        input.group_state,
                    ),
                    None => NodeAction::None,
                }
            }
            SystemdIndicatorMessage::OpenJournal => match self.failed.get() {
                Some(failed_units) => {
                    TerminalCommand::journal(config, failed_units.follow_log_args()).into()
                }
                None => NodeAction::None,
            },
            SystemdIndicatorMessage::OpenLog(command)
            | SystemdIndicatorMessage::InspectCoredump(command) => command.into(),
            SystemdIndicatorMessage::RestartFailedUnit(restart) => {
                match input.scope_bus(self.scope) {
                    BusLink::Connected(scope_bus) => logged_failure_task(
                        format!("systemd: restarting {}", restart.unit),
                        restart_failed_unit(scope_bus, restart),
                    )
                    .into(),
                    BusLink::Connecting | BusLink::ConnectionLost(_) => NodeAction::None,
                }
            }
            SystemdIndicatorMessage::CopyToClipboard(copied) => copy_to_clipboard(copied).into(),
            SystemdIndicatorMessage::SlowJobs(_) | SystemdIndicatorMessage::Shutdown(_) => {
                NodeAction::None
            }
        }
    }

    fn subscription(
        &self,
        input: SystemdInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<SystemdIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => input
                .scope_bus(self.scope)
                .subscription(|scope_bus| {
                    source_subscription(FailedUnitsSource {
                        scope_bus,
                        systemd_unit_scope: self.scope,
                    })
                })
                .map(SystemdIndicatorMessage::Failed),
        }
    }
}
