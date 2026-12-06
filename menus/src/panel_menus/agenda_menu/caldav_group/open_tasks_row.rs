use std::num::NonZeroUsize;

use chrono::{DateTime, Local, NaiveDate};
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Section, SectionTitle, dictionary_table, headed_grouped_table,
            hover_card_source_delivery::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::{
    SnapshotSource,
    caldav_tasks_events::{
        caldav_open_tasks::OpenTaskList,
        caldav_server_provider::CaldavProvider,
        caldav_task_query::{OpenTask, PriorityBand, TaskDeadline, TaskDueStatus, TaskProgress},
        nextcloud_web_links::NextcloudWebRoot,
    },
};
use sottomano_toml_config::{
    panel_menus::agenda_menu::caldav_account::CaldavAccountConfig, severity::Severity,
};

use super::CaldavGroup;
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh, PanelVisibility},
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        agenda_menu::caldav_group::{
            CaldavGroupNode,
            upcoming_events_row::{
                event_date_cell, event_time_cell, linked_title, nextcloud_app_link,
            },
        },
        menu_routing::PanelMenusMessage,
    },
};

const OPEN_TASKS_GLYPH: Phosphor = Phosphor::ListChecks(Weight::Regular);

const LISTED_TASKS: NonZeroUsize = NonZeroUsize::new(16).unwrap();

struct TaskRow<'snapshot> {
    task: &'snapshot OpenTask,
    now: DateTime<Local>,
    provider: &'snapshot CaldavProvider,
}

impl TaskRow<'_> {
    fn due_on(&self) -> Option<NaiveDate> {
        self.task
            .deadline
            .due_moment()
            .map(|due| due.starts_at().date_naive())
    }
}

impl From<&TaskRow<'_>> for TableRecord<4> {
    fn from(task_row: &TaskRow<'_>) -> Self {
        let details_link = task_row
            .provider
            .nextcloud_web_root()
            .and_then(|nextcloud| nextcloud.task_details(task_row.task));
        let title = match details_link {
            Some(url) => linked_title(&task_row.task.summary, url),
            None => task_row.task.summary.as_str().into(),
        };
        TableRecord::with_cells(
            title,
            [
                task_row
                    .task
                    .deadline
                    .due_moment()
                    .map_or(ValueCell::Blank, event_date_cell),
                task_row
                    .task
                    .deadline
                    .due_moment()
                    .map_or(ValueCell::Blank, event_time_cell),
                task_row
                    .task
                    .priority
                    .band()
                    .map_or(ValueCell::Blank, |band| {
                        ValueCell::Hint(band.name().to_owned())
                    }),
                progress_cell(task_row.task),
            ],
        )
        .level(task_severity(task_row.task, task_row.now))
    }
}

fn task_severity(task: &OpenTask, now: DateTime<Local>) -> Severity {
    match task.due_status(now) {
        TaskDueStatus::Overdue => Severity::Critical,
        TaskDueStatus::NotYetDue => match task.priority.band() {
            Some(PriorityBand::High) => Severity::Warning,
            Some(PriorityBand::Low) => Severity::Quiet,
            Some(PriorityBand::Medium) | None => Severity::Normal,
        },
    }
}

fn progress_cell(task: &OpenTask) -> ValueCell {
    match task.progress {
        TaskProgress::PercentComplete(percent) => ValueCell::Hint(format!("{percent} %")),
        TaskProgress::Started => ValueCell::Hint("started".to_owned()),
        TaskProgress::NotStarted => ValueCell::Blank,
    }
}

pub(crate) fn open_tasks_alert(open_tasks: &OpenTaskList, clock: Clock) -> IndicatorAlert {
    let severity = if open_tasks.overdue_task_count(clock.local()) > 0 {
        Severity::Warning
    } else {
        Severity::Normal
    };
    IndicatorAlert::of_severity(OpenTaskList::NAME, severity)
}

pub(crate) fn open_tasks_indicator(open_tasks: &OpenTaskList, clock: Clock) -> GroupIndicator<'_> {
    let label = match open_tasks.overdue_task_count(clock.local()) {
        0 => ReadoutLabel::Unlabeled,
        overdue_count => ReadoutLabel::Labeled(overdue_count.to_string()),
    };
    GroupIndicator::glyph_only(
        OpenTaskList::NAME,
        Phosphor::ListChecks(Weight::Regular).into(),
    )
    .with_alert(open_tasks_alert(open_tasks, clock))
    .with_readout(IndicatorReadout {
        label,
        gauge: ReadoutGauge::Ungauged,
        badge: ReadoutBadge::Unbadged,
    })
    .with_panel_visibility(if open_tasks.tasks.is_empty() {
        PanelVisibility::Hidden
    } else {
        PanelVisibility::Shown
    })
    .with_hover_card(Box::new(move |card_clock| {
        open_tasks_hover_card(open_tasks, card_clock)
    }))
}

pub(crate) fn open_tasks_hover_card(open_tasks: &OpenTaskList, clock: Clock) -> Vec<Section> {
    let now = clock.local();
    let provider = &open_tasks.provider;
    let with_deadline: Vec<&OpenTask> = open_tasks
        .tasks
        .iter()
        .filter(|task| matches!(task.deadline, TaskDeadline::Due(_)))
        .collect();
    let without_deadline = open_tasks.tasks.len() - with_deadline.len();
    let rows: Vec<_> = with_deadline
        .into_iter()
        .map(|task| TaskRow {
            task,
            now,
            provider,
        })
        .collect();
    vec![
        Section::new(
            SectionTitle::captioned(
                "Deadlines",
                format!(
                    "Open tasks with a deadline from all lists, earliest first. Overdue in red, \
                     high priority in yellow, low priority dimmed; {} task lists over CalDAV.",
                    open_tasks.task_list_count
                ),
            ),
            headed_grouped_table(
                [
                    ColumnHeading::titled("Day"),
                    ColumnHeading::titled("Time"),
                    ColumnHeading::titled("Priority"),
                    ColumnHeading::titled("Progress"),
                ],
                rows.chunk_by(|earlier, later| earlier.due_on() == later.due_on()),
            )
            .truncated_to(LISTED_TASKS)
            .without_blank_columns(ValueCell::is_blank),
        ),
        Section::new(
            "Other tasks",
            dictionary_table(
                (without_deadline > 0)
                    .then(|| {
                        LabeledValue::new("Without deadline", Quantity::count(without_deadline))
                    })
                    .into_iter()
                    .chain(nextcloud_app_link(
                        "open Tasks",
                        provider,
                        NextcloudWebRoot::tasks_app,
                    )),
            ),
        ),
    ]
}

impl CaldavGroup {
    pub(super) fn open_tasks_rows(
        &self,
        config: &CaldavAccountConfig,
        clock: Clock,
    ) -> Vec<GroupIndicator<'_>> {
        if self.open_tasks.awaits_first_delivery() && self.account(config).is_none() {
            return Vec::new();
        }
        self.open_tasks
            .indicator_rows(
                |held_snapshot| open_tasks_indicator(held_snapshot, clock).when_shown(),
                OPEN_TASKS_GLYPH.into(),
            )
            .into_iter()
            .map(|tasks_row| self.wired_open_tasks_indicator(tasks_row))
            .collect()
    }

    fn wired_open_tasks_indicator<'view>(
        &'view self,
        tasks_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        tasks_indicator.with_hover_card(Box::new(move |card_clock| {
            self.open_tasks
                .sections_described_by(|snapshot| open_tasks_hover_card(snapshot, card_clock))
        }))
    }
}

pub struct OpenTasksRow<'model> {
    pub group: CaldavGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for OpenTasksRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
