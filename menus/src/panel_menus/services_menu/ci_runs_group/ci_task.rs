use std::{borrow::Cow, time::Duration};

use chrono::{DateTime, Utc};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, SectionWidget, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_durations::duration_text,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    ci_runner_tasks::{
        CiRunnerTasks, CiTask, RunnerAccess, TaskDeadline, TaskRepository, TaskStopControl,
        TaskUsage, TaskWebLog,
    },
    podman_container_engine::libpod_running_containers::EngineReadError,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{CANCEL_RUN_HINT, CiRunsInteraction, CiRunsMessage};
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode, Press},
    process_usage_cells::{approximate_memory_text, cpu_share_quantity},
};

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
pub(super) struct WatchedCiRunner<'snapshot> {
    pub kind: CiRunnerKind,
    pub runner_label: &'snapshot str,
    pub runner: &'snapshot CiRunnerTasks,
}

impl WatchedCiRunner<'_> {
    pub(super) fn status_text(&self) -> String {
        access_failure_text(&self.runner.access).map_or_else(
            || running_count_text(self.runner.tasks.len()),
            str::to_owned,
        )
    }

    pub(super) fn failure_section(&self) -> Option<Section> {
        match &self.runner.access {
            RunnerAccess::Complete => None,
            RunnerAccess::EngineUnreadable(failure) => Some(Section::new(
                "Error",
                SectionWidget::paragraph(failure.to_string()),
            )),
            RunnerAccess::AgentUnreachable(failure) => Some(Section::new(
                "Error",
                SectionWidget::paragraph(failure.to_string()),
            )),
        }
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

fn task_indicator_name(task: &CiTask) -> String {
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
            tracing::debug!("ci runs: task started after the wall clock: {clock_step}");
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

pub(super) struct CiTaskIndicator<'view> {
    pub kind: CiRunnerKind,
    pub task: &'view CiTask,
}

impl CiTaskIndicator<'_> {
    pub(super) fn hover_card(&self) -> Vec<Section> {
        let joined_or_none = |values: &[String]| {
            if values.is_empty() {
                ValueCell::Hint("no container right now".to_owned())
            } else {
                values.join(", ").into()
            }
        };
        let deadline = match self.task.deadline {
            TaskDeadline::NotExposed => None,
            TaskDeadline::At(deadline) => Some(LabeledValue::new(
                "Timeout",
                ValueCell::RelativeMoment(DateTime::<Utc>::from(deadline)),
            )),
        };
        let usage = match self.task.usage {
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
        vec![Section::new(
            "Task",
            dictionary_table(
                [
                    LabeledValue::new("Task", task_full_name(self.task)),
                    LabeledValue::new("Running", joined_or_none(&self.task.activities)),
                    LabeledValue::new("Image", joined_or_none(&self.task.images)),
                ]
                .into_iter()
                .chain(usage)
                .chain(deadline)
                .chain(web_log_entry(&self.task.web_log)),
            ),
        )]
    }
}

impl<'model> PanelNode<'model> for CiTaskIndicator<'model> {
    type Message = CiRunsMessage;
    type Interaction = CiRunsInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from(task_indicator_name(self.task)))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(self.kind.runner_icon())
    }

    fn status(&self) -> StatusLook {
        StatusLook {
            severity: Severity::Good,
            ..StatusLook::default()
        }
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for CiTaskIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        config: &'model Config,
        clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(duration_text(
                task_elapsed_time(self.task, clock),
                config.calendar.locale,
            )),
            ..IndicatorReadout::default()
        }
    }

    fn pressed(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, CiRunsInteraction> {
        match (gesture, &self.task.stop_control) {
            (MouseGesture::RightClick, stop_control @ TaskStopControl::StopContainers { .. }) => {
                Press::Does {
                    does: CANCEL_RUN_HINT,
                    interaction: CiRunsInteraction::CancelRun(
                        self.task.run_label.clone(),
                        stop_control.clone(),
                    ),
                }
            }
            _ => Press::Inert,
        }
    }
}
