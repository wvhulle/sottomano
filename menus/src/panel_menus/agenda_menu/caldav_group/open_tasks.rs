use std::num::NonZeroUsize;

use chrono::{DateTime, Local, NaiveDate};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table, headed_grouped_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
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
use sottomano_toml_config::{Config, severity::Severity};

use super::{CaldavGroup, CaldavMessage};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Absence, Held, Indicator, PanelNode, Presence},
    },
    panel_menus::agenda_menu::caldav_group::upcoming_events::{
        event_date_cell, event_time_cell, linked_title, nextcloud_app_link,
    },
};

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

pub struct OpenTasks<'model> {
    pub caldav: &'model CaldavGroup,
    pub configured: Presence,
}

impl<'model> PanelNode<'model> for OpenTasks<'model> {
    type Message = CaldavMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(OpenTaskList::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::ListChecks(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        self.caldav
            .open_tasks
            .sections_described_by(|snapshot| open_tasks_hover_card(snapshot, clock))
    }
}

impl<'model> Indicator<'model> for OpenTasks<'model> {
    type Reading = OpenTaskList;

    fn reading(&self) -> Held<'model, OpenTaskList> {
        match (Held::from(&self.caldav.open_tasks), self.configured) {
            (Held::Absent(absence), Presence::Unlisted) => Held::Absent(Absence {
                presence: Presence::Unlisted,
                ..absence
            }),
            (held, _) => held,
        }
    }

    fn listed(&self, open_tasks: &'model OpenTaskList) -> Presence {
        if open_tasks.tasks.is_empty() {
            Presence::Unlisted
        } else {
            Presence::Listed
        }
    }

    fn readout(
        &self,
        open_tasks: &'model OpenTaskList,
        _config: &'model Config,
        clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match open_tasks.overdue_task_count(clock.local()) {
                0 => ReadoutLabel::Unlabeled,
                overdue_count => ReadoutLabel::Labeled(overdue_count.to_string()),
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        open_tasks: &'model OpenTaskList,
        _config: &'model Config,
        clock: Clock,
    ) -> IndicatorAlert {
        open_tasks_alert(open_tasks, clock)
    }
}
