use std::{borrow::Cow, time::Duration};

use chrono::{DateTime, Utc};
use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Element, Task};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
    },
    process_usage_cells::{approximate_memory_text, cpu_share_quantity},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_durations::duration_text,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_figures,
    },
};
use sottomano_system_commands::{
    ci_runner_tasks::libpod_container_stop::stop_task_containers,
    sink_write_errors::GuestPowerError,
};
use sottomano_system_readings::{
    ci_runner_tasks::{
        CiRunnerTasks, CiTask, RunnerAccess, TaskDeadline, TaskRepository, TaskStopControl,
        TaskUsage, TaskWebLog, forgejo_runner_tasks::ForgejoRunnerTasksSource,
        woodpecker_agent_tasks::WoodpeckerAgentTasksSource,
    },
    podman_container_engine::libpod_running_containers::EngineReadError,
};
use sottomano_toml_config::{Config, severity::Severity};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CiRunnerKind {
    Woodpecker,
    Forgejo,
}

impl CiRunnerKind {
    pub(super) const fn runner_icon(self) -> IconGlyph {
        match self {
            CiRunnerKind::Woodpecker => IconGlyph::Phosphor(Phosphor::Bird(Weight::Regular)),
            CiRunnerKind::Forgejo => IconGlyph::SimpleIcon(SimpleIcon::Forgejo),
        }
    }
}

#[derive(Clone, Copy)]
pub enum RunnerSourceValue<'snapshot> {
    Woodpecker(&'snapshot LatestSourceValue<WoodpeckerAgentTasksSource>),
    Forgejo(&'snapshot LatestSourceValue<ForgejoRunnerTasksSource>),
}

impl RunnerSourceValue<'_> {
    pub fn titled_section(
        self,
        title: &'static str,
        describe: impl FnOnce() -> SectionBody,
    ) -> Section {
        match self {
            RunnerSourceValue::Woodpecker(woodpecker) => {
                woodpecker.titled_section(title, |_| describe())
            }
            RunnerSourceValue::Forgejo(forgejo) => forgejo.titled_section(title, |_| describe()),
        }
    }
}

#[derive(Clone, Copy)]
pub struct WatchedCiRunner<'snapshot> {
    pub kind: CiRunnerKind,
    pub runner_label: &'snapshot str,
    pub runner: &'snapshot CiRunnerTasks,
    pub source: RunnerSourceValue<'snapshot>,
}

#[derive(Clone, Copy)]
pub struct CiTaskFromParent<'parent> {
    pub watched: WatchedCiRunner<'parent>,
    pub task: &'parent CiTask,
}

impl WatchedCiRunner<'_> {
    pub(super) fn status_text(&self) -> String {
        access_failure_text(&self.runner.access).map_or_else(
            || running_count_text(self.runner.tasks.len()),
            str::to_owned,
        )
    }

    pub(super) fn failure_section(&self) -> Option<Section> {
        let failure_text = match &self.runner.access {
            RunnerAccess::Complete => return None,
            RunnerAccess::EngineUnreadable(failure) => failure.to_string(),
            RunnerAccess::AgentUnreachable(failure) => failure.to_string(),
        };
        Some(self.source.titled_section("Error", || SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph(failure_text),
        }))
    }
}

fn running_count_text(running_count: usize) -> String {
    format!("{running_count} running")
}

pub(super) fn access_failure_text(access: &RunnerAccess) -> Option<&'static str> {
    match access {
        RunnerAccess::Complete => None,
        RunnerAccess::EngineUnreadable(EngineReadError::SocketDenied) => {
            Some("no access: socket denied")
        }
        RunnerAccess::EngineUnreadable(EngineReadError::SocketMissing) => {
            Some("engine socket missing")
        }
        RunnerAccess::EngineUnreadable(_) => Some("engine unreadable"),
        RunnerAccess::AgentUnreachable(_) => Some("agent unreachable"),
    }
}

pub(super) fn task_indicator_name(task: &CiTask) -> String {
    match task.repository.short_name() {
        Some(short_name) => format!("{short_name} {}", task.run_label),
        None => format!("task {}", task.run_label),
    }
}

fn task_full_name(task: &CiTask) -> String {
    match &task.repository {
        TaskRepository::Named(full_name) => format!("{full_name} {}", task.run_label),
        TaskRepository::NotYetKnown => format!("task {}", task.run_label),
    }
}

pub(super) fn task_elapsed_time(task: &CiTask, clock: Clock) -> Duration {
    clock
        .wall
        .duration_since(task.started_at)
        .unwrap_or_else(|clock_step| {
            tracing::debug!(%clock_step, "ci runs: task started after the wall clock");
            Duration::ZERO
        })
}

fn web_log_entry(web_log: &TaskWebLog) -> Option<LabeledValue> {
    match web_log {
        TaskWebLog::Linked(url) => Some(LabeledValue::new(
            "Log",
            ValueCell::Link {
                label: "open in browser".to_owned(),
                url: url.clone(),
            },
        )),
        TaskWebLog::NotKnown => None,
    }
}

fn task_hover_card(watched: WatchedCiRunner<'_>, task: &CiTask) -> Vec<Section> {
    let joined_or_none = |values: &[String]| {
        if values.is_empty() {
            ValueCell::Hint("no container right now".to_owned())
        } else {
            values.join(", ").into()
        }
    };
    let deadline = match task.deadline {
        TaskDeadline::NotExposed => None,
        TaskDeadline::At(deadline) => Some(LabeledValue::new(
            "Timeout",
            ValueCell::RelativeMoment(DateTime::<Utc>::from(deadline)),
        )),
    };
    let usage = match task.usage {
        TaskUsage::NoContainerNow => Vec::new(),
        TaskUsage::Measured {
            cpu_load,
            resident_memory,
        } => cpu_share_quantity(cpu_load)
            .map(|cpu_share| LabeledValue::new("CPU load", cpu_share))
            .into_iter()
            .chain([LabeledValue::new(
                "Memory",
                approximate_memory_text(resident_memory),
            )])
            .collect(),
    };
    vec![watched.source.titled_section("Task", || {
        SectionBody::from(dictionary_table(
            [
                LabeledValue::new("Task", task_full_name(task)),
                LabeledValue::new("Running", joined_or_none(&task.activities)),
                LabeledValue::new("Image", joined_or_none(&task.images)),
            ]
            .into_iter()
            .chain(usage)
            .chain(deadline)
            .chain(web_log_entry(&task.web_log)),
        ))
    })]
}

const CANCEL_RUN_HINT: &str = "Cancel run";

const RUNNING_TASK_LOOK: StatusLook = StatusLook {
    severity: Severity::Normal,
    activity: Activity::On,
};

pub struct CiTaskRow {
    pub kind: CiRunnerKind,
    pub title: String,
    pub run_label: String,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum CiTaskMessage {
    CancelRun(TaskStopControl),
    CancelFinished(Result<(), GuestPowerError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CiTaskMessage {
    fn from(message: NodeStateMessage) -> Self {
        CiTaskMessage::State(message)
    }
}

impl CiTaskRow {
    fn icon_view<'node>(&self, config: &Config) -> Element<'node, CiTaskMessage> {
        status_glyph(
            self.kind.runner_icon(),
            RUNNING_TASK_LOOK,
            config.theme.font.icon_size_px,
        )
    }
}

impl PanelNode for CiTaskRow {
    type Message = CiTaskMessage;
    type FromParent<'parent> = CiTaskFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CiTaskMessage> {
        fn value_view<'node>(
            config: &'node Config,
            clock: Clock,
            task: &CiTask,
        ) -> Element<'node, CiTaskMessage> {
            panel_figures(
                &config.theme.font,
                duration_text(task_elapsed_time(task, clock), config.calendar.locale),
            )
            .into()
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(value_view(config, clock, from_parent.task))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config))
                .value(value_view(config, clock, from_parent.task))
                .pressed_by(self.gestures(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, clock, from_parent.task),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, CiTaskMessage> {
        NodeGestures {
            gestures: match &from_parent.task.stop_control {
                stop_control @ TaskStopControl::StopContainers { .. } => vec![NodeGesture {
                    gesture: MouseGesture::RightClick,
                    does: Cow::Borrowed(CANCEL_RUN_HINT),
                    response: GestureResponse::Sends(CiTaskMessage::CancelRun(
                        stop_control.clone(),
                    )),
                }],
                TaskStopControl::NoContainerNow => Vec::new(),
            },
        }
    }

    fn update(
        &mut self,
        message: CiTaskMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CiTaskMessage> {
        match message {
            CiTaskMessage::CancelRun(stop_control) => match stop_control {
                TaskStopControl::NoContainerNow => NodeAction::None,
                TaskStopControl::StopContainers {
                    engine_socket,
                    container_ids,
                } => Task::perform(
                    async move { stop_task_containers(&engine_socket, &container_ids).await },
                    CiTaskMessage::CancelFinished,
                )
                .into(),
            },
            CiTaskMessage::CancelFinished(Ok(())) => {
                tracing::info!(run = %self.run_label, "stopped the containers of a CI run");
                NodeAction::None
            }
            CiTaskMessage::CancelFinished(Err(error)) => {
                tracing::warn!(run = %self.run_label, error = %error, "could not cancel a CI run");
                NodeAction::None
            }
            CiTaskMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for CiTaskRow {
    fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.title.clone()))
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = task_hover_card(from_parent.watched, from_parent.task);
        self.gestures(config, from_parent).hover_card(sections)
    }
}
