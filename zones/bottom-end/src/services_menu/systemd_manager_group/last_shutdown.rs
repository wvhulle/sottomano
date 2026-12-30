use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use iced::{Element, Subscription, alignment::Horizontal};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, GestureResponse, IndicatorNode, Liveness, NodeAction, NodeGestures,
    NodeValue, Presence, PressStates, SectionNode,
    panel_node::PanelNode,
    press_states::{PressNode, PressOffer},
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
        hover_card_body::{Caption, SectionBody, SectionContent, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::ValueCell,
    },
    indicator_keys::systemd_indicators::SystemdIndicatorKey,
    localized_text::localized_durations::duration_text,
    shell_theme::{
        engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source,
    systemd_units_journal::journal_previous_shutdown::{
        JobResult, LastShutdown, LastShutdownSource, StopOutcome, UnitStop,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{SystemdIndicatorMessage, SystemdInput, SystemdManagerGroup};

fn unit_stop_table_row(unit_stop: &UnitStop) -> TableRecord<2> {
    let cells = match &unit_stop.outcome {
        StopOutcome::Unfinished => ["did not finish".into(), ValueCell::Blank],
        StopOutcome::Finished {
            duration,
            job_result,
            ..
        } => [
            ValueCell::duration(*duration),
            if *job_result == JobResult::Done {
                ValueCell::Blank
            } else {
                job_result.to_string().into()
            },
        ],
    };
    TableRecord::with_cells(unit_stop.unit.name(), cells).level(unit_stop.outcome.severity())
}

fn last_shutdown_section(shutdown: &LastShutdown) -> SectionBody {
    if shutdown.slowest_stops.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no slow stops recorded".into()),
        };
    }
    SectionBody {
        caption: Caption::Captioned(
            "From the previous boot's journal: shutdown start to its last entry. Amber stops \
             crossed slow_unit_after or never finished."
                .into(),
        ),
        content: SectionContent::Table(headed_table(
            [
                ColumnHeading::titled("Took"),
                ColumnHeading::titled("Result").align_x(Horizontal::Left),
            ],
            shutdown.slowest_stops.iter().map(unit_stop_table_row),
        )),
    }
}

fn shutdown_severity(shutdown: &LastShutdown) -> Severity {
    shutdown
        .slowest_stops
        .iter()
        .map(|stop| stop.outcome.severity())
        .max()
        .unwrap_or_default()
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LastShutdownSection {
    SlowestStops,
}

pub struct LastShutdownIndicator {
    pub state: ChildState,
    pub shutdown: LatestSourceValue<LastShutdownSource>,
    pub sections: BTreeMap<LastShutdownSection, SectionNode<LastShutdownIndicator>>,
    pub press_states: PressStates<LastShutdownIndicator, ()>,
}

impl Default for LastShutdownIndicator {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            shutdown: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                LastShutdownSection::SlowestStops,
                SectionNode::<LastShutdownIndicator>::listed(
                    LastShutdownSource::NAME,
                    |node, _input, _config, _clock| node.shutdown.section(last_shutdown_section),
                ),
            )]),

            press_states: PressStates {
                current: |node, _input| match node.shutdown.get() {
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

impl LastShutdownIndicator {
    fn status_look(&self) -> StatusLook {
        StatusLook {
            severity: self
                .shutdown
                .get()
                .map_or(Severity::Normal, shutdown_severity),
            ..StatusLook::default()
        }
    }
}

impl Display for LastShutdownIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        SystemdIndicatorKey::LastShutdown.fmt(formatter)
    }
}

impl Index<LastShutdownSection> for LastShutdownIndicator {
    type Output = SectionNode<LastShutdownIndicator>;

    fn index(&self, section: LastShutdownSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for LastShutdownIndicator {
    type ChildKey = LastShutdownSection;
    type Child = SectionNode<LastShutdownIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = SystemdInput<'parent>;
    type Message = SystemdIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = LastShutdownSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<SystemdManagerGroup> for LastShutdownIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, _input: SystemdInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(&self.shutdown).presence(|_shutdown| Presence::Listed)
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Power(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: SystemdInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, SystemdIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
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
        clock: Clock,
    ) -> ControlledValue<'node, SystemdIndicatorMessage> {
        let look = self
            .state
            .indicator()
            .recovery
            .shown_look(self.status_look(), clock);
        ControlledValue::Uncontrolled(NodeValue::from(&self.shutdown).view(config, |shutdown| {
            panel_figures(
                &config.theme.font,
                duration_text(shutdown.duration, config.calendar.locale),
            )
            .style(look.text_style())
            .into()
        }))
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
        _input: SystemdInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<SystemdIndicatorMessage>> {
        match message {
            SystemdIndicatorMessage::Shutdown(delivery) => {
                self.shutdown.receive(delivery, clock);
                match self.shutdown.get() {
                    Some(shutdown) => self.state.indicator_mut().observed(
                        shutdown_severity(shutdown),
                        config,
                        clock,
                    ),
                    None => NodeAction::None,
                }
            }
            SystemdIndicatorMessage::OpenJournal => match self.shutdown.get() {
                Some(shutdown) => {
                    TerminalCommand::journal(config, shutdown.follow_log_args()).into()
                }
                None => NodeAction::None,
            },
            SystemdIndicatorMessage::OpenLog(command) => command.into(),
            SystemdIndicatorMessage::Failed(_)
            | SystemdIndicatorMessage::SlowJobs(_)
            | SystemdIndicatorMessage::InspectCoredump(_)
            | SystemdIndicatorMessage::RestartFailedUnit(_)
            | SystemdIndicatorMessage::CopyToClipboard(_) => NodeAction::None,
        }
    }

    fn subscription(
        &self,
        _input: SystemdInput<'_>,
        liveness: Liveness,
        config: &Config,
    ) -> Subscription<SystemdIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => source_subscription(LastShutdownSource {
                slow_stop: config.panel_menus.services.systemd.slow_unit_after,
            })
            .map(SystemdIndicatorMessage::Shutdown),
        }
    }
}
