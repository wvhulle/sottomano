use std::{
    borrow::Cow,
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use chrono::{DateTime, Utc};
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
    indicator_alert::{NodeAlert, ToastSource},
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
        hover_card_body::{Caption, SectionBody, SectionContent, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::ValueCell,
    },
    indicator_keys::systemd_indicators::SystemdIndicatorKey,
    localized_text::{localized_durations::duration_text, localized_time::LocalizedTimeFormat},
    notification_toasts::{
        ongoing_toast::{OngoingToast, moment_text},
        toast_body::definition_list,
    },
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    systemd_units_journal::{
        SystemdUnitScope,
        slow_running_jobs::{SlowJob, SlowJobs, SlowJobsSource},
    },
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity},
};

use super::{SystemdIndicatorMessage, SystemdInput, SystemdManagerGroup, unit_toast_key};

fn slow_job_table_row(slow_job: &SlowJob) -> TableRecord<2> {
    TableRecord::with_cells(
        slow_job.unit.clone(),
        [
            slow_job.job_type.clone().into(),
            ValueCell::Time {
                at: slow_job.started_at.into(),
                format: LocalizedTimeFormat::TimeOfDay,
            },
        ],
    )
    .level(Severity::Warning)
}

pub(super) fn slow_jobs_alert(
    jobs: &SlowJobs,
    config: &Config,
    clock: Clock,
) -> NodeAlert<ChildEvent<SystemdIndicatorMessage>> {
    let open_log = |args| {
        ChildEvent::Node(SystemdIndicatorMessage::OpenLog(TerminalCommand::journal(
            config, args,
        )))
    };
    let locale = config.calendar.locale;
    let slow_job_toasts = jobs.jobs.iter().map(|job| {
        let activity = match job.job_type.as_str() {
            "start" => Cow::Borrowed("starting"),
            "stop" => Cow::Borrowed("stopping"),
            "restart" => Cow::Borrowed("restarting"),
            "reload" => Cow::Borrowed("reloading"),
            other => Cow::Owned(format!("running its {other} job")),
        };
        let scope_name = match jobs.scope {
            SystemdUnitScope::UserSession => "user",
            SystemdUnitScope::SystemWide => "system",
        };
        OngoingToast::new(
            Cow::Borrowed(slow_jobs_key(jobs.scope).title()),
            unit_toast_key(slow_jobs_key(jobs.scope), job.unit.clone()),
            Severity::Warning,
            Cow::Owned(format!("{} {activity} slowly", job.unit)),
            job.started_at,
            open_log(jobs.scope.follow_units_log_args([job.unit.as_str()])),
        )
        .with_body(definition_list([
            (
                "Since",
                moment_text(DateTime::<Utc>::from(job.started_at), clock.utc(), locale),
            ),
            ("Scope", scope_name.to_owned()),
        ]))
    });
    NodeAlert::new(
        Severity::Normal,
        ToastSource::Ongoing(slow_job_toasts.collect()),
    )
    .warning_past(
        Crossing::Above,
        &config.panel_menus.services.systemd.slow_unit_after,
        |slow_after| format!("{} of running", duration_text(*slow_after, locale)),
    )
}

pub(super) fn slow_jobs_section(jobs: &SlowJobs) -> SectionBody {
    if jobs.jobs.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no slow jobs".into()),
        };
    }
    SectionBody {
        caption: Caption::Captioned(
            "Start or stop jobs still running after slow_unit_after; each also raises a toast."
                .into(),
        ),
        content: SectionContent::Table(headed_table(
            [
                ColumnHeading::titled("Job").align_x(Horizontal::Left),
                ColumnHeading::titled("Since"),
            ],
            jobs.jobs.iter().map(slow_job_table_row),
        )),
    }
}

pub(super) const fn slow_jobs_key(scope: SystemdUnitScope) -> SystemdIndicatorKey {
    match scope {
        SystemdUnitScope::UserSession => SystemdIndicatorKey::SlowUserJobs,
        SystemdUnitScope::SystemWide => SystemdIndicatorKey::SlowSystemJobs,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlowJobsIndicatorSection {
    Units,
}

pub struct SlowJobsIndicator {
    pub state: ChildState,
    pub scope: SystemdUnitScope,
    pub jobs: LatestSourceValue<SlowJobsSource>,
    pub sections: BTreeMap<SlowJobsIndicatorSection, SectionNode<SlowJobsIndicator>>,
    pub press_states: PressStates<SlowJobsIndicator, ()>,
}

impl From<SystemdUnitScope> for SlowJobsIndicator {
    fn from(scope: SystemdUnitScope) -> Self {
        Self {
            state: ChildState::default(),
            scope,
            jobs: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                SlowJobsIndicatorSection::Units,
                SectionNode::<SlowJobsIndicator>::listed(
                    SlowJobsSource::NAME,
                    |node, _input, _config, _clock| node.jobs.section(slow_jobs_section),
                ),
            )]),

            press_states: PressStates {
                current: |node, _input| match node.jobs.get() {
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

impl SlowJobsIndicator {
    fn unit_count(&self) -> usize {
        self.jobs.get().map_or(0, |slow_jobs| slow_jobs.jobs.len())
    }

    fn status_look(&self) -> StatusLook {
        match self.unit_count() {
            0 => StatusLook::default(),
            _ => StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            },
        }
    }

    fn badge(&self) -> ReadoutBadge {
        match self.unit_count() {
            0 => ReadoutBadge::Unbadged,
            count => ReadoutBadge::Counted(count),
        }
    }
}

impl Display for SlowJobsIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        slow_jobs_key(self.scope).fmt(formatter)
    }
}

impl Index<SlowJobsIndicatorSection> for SlowJobsIndicator {
    type Output = SectionNode<SlowJobsIndicator>;

    fn index(&self, section: SlowJobsIndicatorSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for SlowJobsIndicator {
    type ChildKey = SlowJobsIndicatorSection;
    type Child = SectionNode<SlowJobsIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = SystemdInput<'parent>;
    type Message = SystemdIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = SlowJobsIndicatorSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<SystemdManagerGroup> for SlowJobsIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, _input: SystemdInput<'_>, _clock: Clock) -> Presence {
        match NodeValue::from(&self.jobs) {
            NodeValue::Fresh(slow_jobs) | NodeValue::Stale(slow_jobs)
                if slow_jobs.jobs.is_empty() =>
            {
                Presence::Unlisted
            }
            NodeValue::Fresh(_) | NodeValue::Stale(_) => Presence::Listed,
            NodeValue::Missing(cause) => cause.presence(),
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::HourglassMedium(Weight::Regular).into()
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
        _clock: Clock,
    ) -> ControlledValue<'node, SystemdIndicatorMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(&self.jobs).view(config, |_slow_jobs| Space::new().into()),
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
            SystemdIndicatorMessage::SlowJobs(delivery) => {
                self.jobs.receive(delivery, clock);
                match self.jobs.get() {
                    Some(slow_jobs) => self.state.raised(
                        slow_jobs_alert(slow_jobs, config, clock),
                        self.to_string(),
                        config,
                        clock,
                        input.group_state,
                    ),
                    None => NodeAction::None,
                }
            }
            SystemdIndicatorMessage::OpenJournal => match self.jobs.get() {
                Some(slow_jobs) => {
                    TerminalCommand::journal(config, slow_jobs.follow_log_args()).into()
                }
                None => NodeAction::None,
            },
            SystemdIndicatorMessage::OpenLog(command) => command.into(),
            SystemdIndicatorMessage::Failed(_)
            | SystemdIndicatorMessage::Shutdown(_)
            | SystemdIndicatorMessage::InspectCoredump(_)
            | SystemdIndicatorMessage::RestartFailedUnit(_)
            | SystemdIndicatorMessage::CopyToClipboard(_) => NodeAction::None,
        }
    }

    fn subscription(
        &self,
        input: SystemdInput<'_>,
        liveness: Liveness,
        config: &Config,
    ) -> Subscription<SystemdIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => input
                .scope_bus(self.scope)
                .subscription(|scope_bus| {
                    source_subscription(SlowJobsSource {
                        scope_bus,
                        scope: self.scope,
                        slow_after: config.panel_menus.services.systemd.slow_unit_after,
                    })
                })
                .map(SystemdIndicatorMessage::SlowJobs),
        }
    }
}
