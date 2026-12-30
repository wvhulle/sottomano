use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
    time::Duration,
};

use chrono::{DateTime, Utc};
use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use iced::{Element, Task};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildEvent, ChildState, GestureResponse, IndicatorNode, NodeAction, NodeGestures,
        PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
    },
    process_usage_cells::{approximate_memory_text, cpu_share_quantity},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_keys::ci_run_indicators::CiRunnerKind,
    localized_text::localized_durations::duration_text,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_figures,
    },
};
use sottomano_system_commands::ci_runner_tasks::libpod_container_stop::stop_task_containers;
use sottomano_system_readings::ci_runner_tasks::{
    CiTask, TaskDeadline, TaskRepository, TaskStopControl, TaskUsage, TaskWebLog,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    CiRunMessage, CiRunsGroup,
    ci_runner_watches::{CiRunnerReadings, WatchedCiRunner},
};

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

fn task_elapsed_time(task: &CiTask, clock: Clock) -> Duration {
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

fn task_section_body(task: &CiTask) -> SectionBody {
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
}

const RUNNING_TASK_LOOK: StatusLook = StatusLook {
    severity: Severity::Normal,
    activity: Activity::On,
};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CiTaskSection {
    Task,
}

pub struct CiTaskIndicator {
    pub state: ChildState,
    pub runner_kind: CiRunnerKind,
    pub runner_label: String,
    pub task: CiTask,
    pub sections: BTreeMap<CiTaskSection, SectionNode<CiTaskIndicator>>,
    pub press_states: PressStates<CiTaskIndicator, ()>,
}

impl CiTaskIndicator {
    pub(crate) fn listed_sections() -> BTreeMap<CiTaskSection, SectionNode<CiTaskIndicator>> {
        BTreeMap::from([(
            CiTaskSection::Task,
            SectionNode::<CiTaskIndicator>::listed("Task", |node, input, _config, _clock| {
                input.runner_section(
                    node.runner_kind,
                    &node.runner_label,
                    "Task",
                    task_section_body(&node.task),
                )
            }),
        )])
    }

    pub(crate) fn listed_presses() -> PressStates<CiTaskIndicator, ()> {
        PressStates {
            current: |node, _input| match node.task.stop_control {
                TaskStopControl::StopContainers { .. } => PressOffer::Offered(()),
                TaskStopControl::NoContainerNow => PressOffer::Unoffered,
            },
            presses: BTreeMap::from([(
                (),
                vec![PressNode {
                    gesture: MouseGesture::RightClick,
                    does: "Cancel run",
                    respond: |_node, (), _input, _config| {
                        GestureResponse::Sends(CiRunMessage::CancelRun)
                    },
                }],
            )]),
        }
    }
}

impl CiTaskIndicator {
    #[must_use]
    pub fn running(watched: &WatchedCiRunner<'_>, task: &CiTask) -> Self {
        Self {
            state: ChildState::default(),
            runner_kind: watched.kind,
            runner_label: watched.runner_label.to_owned(),
            task: task.clone(),
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
        }
    }
}

impl Display for CiTaskIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&task_indicator_name(&self.task))
    }
}

impl Index<CiTaskSection> for CiTaskIndicator {
    type Output = SectionNode<CiTaskIndicator>;

    fn index(&self, section: CiTaskSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CiTaskIndicator {
    type ChildKey = CiTaskSection;
    type Child = SectionNode<CiTaskIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent CiRunnerReadings;
    type Message = CiRunMessage;

    fn child_keys(&self) -> impl Iterator<Item = CiTaskSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<CiRunsGroup> for CiTaskIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        self.runner_kind.runner_icon()
    }

    fn icon<'node>(
        &'node self,
        _input: &'node CiRunnerReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, CiRunMessage> {
        status_glyph(
            self.runner_kind.runner_icon(),
            RUNNING_TASK_LOOK,
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        _input: &'node CiRunnerReadings,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, CiRunMessage> {
        ControlledValue::Uncontrolled(
            panel_figures(
                &config.theme.font,
                duration_text(task_elapsed_time(&self.task, clock), config.calendar.locale),
            )
            .into(),
        )
    }

    fn gestures<'node>(
        &'node self,
        input: &'node CiRunnerReadings,
        config: &'node Config,
    ) -> NodeGestures<'node, CiRunMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }

    fn update(
        &mut self,
        message: CiRunMessage,
        _input: &CiRunnerReadings,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<CiRunMessage>> {
        match message {
            CiRunMessage::CancelRun => match &self.task.stop_control {
                TaskStopControl::NoContainerNow => NodeAction::None,
                TaskStopControl::StopContainers {
                    engine_socket,
                    container_ids,
                } => {
                    let engine_socket = engine_socket.clone();
                    let container_ids = container_ids.clone();
                    Task::perform(
                        async move { stop_task_containers(&engine_socket, &container_ids).await },
                        |outcome| ChildEvent::Node(CiRunMessage::CancelFinished(outcome)),
                    )
                    .into()
                }
            },
            CiRunMessage::CancelFinished(Ok(())) => {
                tracing::info!(run = %self.task.run_label, "stopped the containers of a CI run");
                NodeAction::None
            }
            CiRunMessage::CancelFinished(Err(error)) => {
                tracing::warn!(run = %self.task.run_label, error = %error, "could not cancel a CI run");
                NodeAction::None
            }
        }
    }
}
