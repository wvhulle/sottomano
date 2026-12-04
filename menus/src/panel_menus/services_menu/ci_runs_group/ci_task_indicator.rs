use std::time::Duration;

use chrono::{DateTime, Locale, Utc};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, SectionWidget, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_durations::duration_text,
};
use sottomano_system_readings::{
    ci_runner_tasks::{
        CiRunnerTasks, CiTask, RunnerAccess, TaskDeadline, TaskRepository, TaskStopControl,
        TaskUsage, TaskWebLog,
    },
    podman_container_engine::libpod_running_containers::EngineReadError,
};
use sottomano_toml_config::severity::Severity;

use super::{CANCEL_RUN_HINT, CiRunnerReference, CiRunsGroup, CiRunsInteraction};
use crate::group_indicators::{
    group_indicator::GroupIndicator,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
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

impl<'view> CiTaskIndicator<'view> {
    pub(super) fn indicator(self, clock: Clock, locale: Locale) -> GroupIndicator<'view> {
        GroupIndicator::glyph_only(task_indicator_name(self.task), self.kind.runner_icon())
            .with_severity(Severity::Good)
            .with_readout(IndicatorReadout {
                label: ReadoutLabel::Labeled(duration_text(
                    task_elapsed_time(self.task, clock),
                    locale,
                )),
                gauge: ReadoutGauge::Ungauged,
                badge: ReadoutBadge::Unbadged,
            })
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }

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

impl CiRunsGroup {
    pub(super) fn ci_task_row<'view>(
        &'view self,
        runner_kind: CiRunnerKind,
        task: &'view CiTask,
        task_reference: CiRunnerReference,
        clock: Clock,
        locale: Locale,
    ) -> GroupIndicator<'view> {
        let task_indicator = CiTaskIndicator {
            kind: runner_kind,
            task,
        }
        .indicator(clock, locale)
        .with_hover_card(Box::new(move |_| {
            self.runner_hover_card(&task_reference, |watched_runner| {
                Some(
                    CiTaskIndicator {
                        kind: watched_runner.kind,
                        task,
                    }
                    .hover_card(),
                )
            })
        }));
        match &task.stop_control {
            TaskStopControl::NoContainerNow => task_indicator,
            stop_control @ TaskStopControl::StopContainers { .. } => task_indicator.on_right_press(
                CANCEL_RUN_HINT,
                CiRunsInteraction::CancelRun(task.run_label.clone(), stop_control.clone()),
            ),
        }
    }
}
