use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    num::NonZeroUsize,
    ops::Index,
};

use chrono::{DateTime, Local, NaiveDate};
use corredo::popovers::ControlledValue;
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, NodeAction, NodeValue, Presence, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, headed_grouped_table,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::ValueCell,
    },
    shell_theme::{
        engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source,
    caldav_tasks_events::{
        caldav_open_tasks::{OpenTaskList, OpenTaskListSource, TasksAppLink},
        caldav_server_provider::CaldavProvider,
        caldav_task_query::{OpenTask, PriorityBand, TaskDeadline, TaskDueStatus, TaskProgress},
        nextcloud_web_links::NextcloudWebRoot,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    CaldavGroup, CaldavInput,
    upcoming_events::{event_date_cell, event_time_cell, linked_title, nextcloud_app_link},
};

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

fn open_tasks_section(
    open_tasks: &OpenTaskList,
    maximum_table_rows: NonZeroUsize,
    clock: Clock,
) -> SectionBody {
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
    let without_deadline_note = match without_deadline {
        0 => String::new(),
        count => format!(" {count} more have no deadline."),
    };
    let caption = format!(
        "Open tasks with a deadline from all lists, earliest first. Overdue in red, high priority \
         in yellow, low priority dimmed; {} task lists over CalDAV.{without_deadline_note}",
        open_tasks.task_list_count
    );
    if rows.is_empty() {
        return SectionBody {
            caption: Caption::Captioned(caption),
            content: SectionContent::Paragraph("no open tasks with a deadline".into()),
        };
    }
    SectionBody {
        caption: Caption::Captioned(caption),
        content: SectionContent::Table(
            headed_grouped_table(
                [
                    ColumnHeading::titled("Day"),
                    ColumnHeading::titled("Time"),
                    ColumnHeading::titled("Priority"),
                    ColumnHeading::titled("Progress"),
                ],
                rows.chunk_by(|earlier, later| earlier.due_on() == later.due_on()),
            )
            .truncated_to(maximum_table_rows)
            .without_blank_columns(ValueCell::is_blank),
        ),
    }
}

fn tasks_app_section(tasks_app: &TasksAppLink) -> SectionBody {
    match nextcloud_app_link(
        "open Tasks",
        &tasks_app.provider,
        NextcloudWebRoot::tasks_app,
    ) {
        Some(link) => SectionBody::from(dictionary_table([link])),
        None => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("the CalDAV server has no web app to link".into()),
        },
    }
}

fn overdue_severity(open_tasks: &OpenTaskList, clock: Clock) -> Severity {
    match open_tasks.overdue_task_count(clock.local()) {
        0 => Severity::Normal,
        _ => Severity::Warning,
    }
}

pub struct OpenTasks {
    pub state: ChildState,
    pub sections: BTreeMap<OpenTasksSection, SectionNode<OpenTasks>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OpenTasksSection {
    Tasks,
    TasksApp,
}

impl Default for OpenTasks {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    OpenTasksSection::Tasks,
                    SectionNode::<OpenTasks>::listed(
                        OpenTaskListSource::NAME,
                        |_node, input, config, clock| {
                            input.tasks.section(|open_tasks| {
                                open_tasks_section(
                                    open_tasks,
                                    config.hover_cards.maximum_table_rows,
                                    clock,
                                )
                            })
                        },
                    ),
                ),
                (
                    OpenTasksSection::TasksApp,
                    SectionNode::<OpenTasks>::listed(
                        "Tasks app",
                        |_node, input, _config, _clock| {
                            input.tasks.section(|open_tasks| {
                                tasks_app_section(&TasksAppLink::from(open_tasks))
                            })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for OpenTasks {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(OpenTaskListSource::NAME)
    }
}

impl Index<OpenTasksSection> for OpenTasks {
    type Output = SectionNode<OpenTasks>;

    fn index(&self, section: OpenTasksSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for OpenTasks {
    type ChildKey = OpenTasksSection;
    type Child = SectionNode<OpenTasks>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = CaldavInput<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = OpenTasksSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<CaldavGroup> for OpenTasks {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: CaldavInput<'_>, _clock: Clock) -> Presence {
        match NodeValue::from(input.tasks) {
            NodeValue::Missing(cause) => match input.configured {
                Presence::Unlisted => Presence::Unlisted,
                Presence::Listed => cause.presence(),
            },
            NodeValue::Fresh(open_tasks) | NodeValue::Stale(open_tasks)
                if open_tasks.tasks.is_empty() =>
            {
                Presence::Unlisted
            }
            NodeValue::Fresh(_) | NodeValue::Stale(_) => Presence::Listed,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::ListChecks(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: CaldavInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Infallible> {
        let look = StatusLook {
            severity: match input.tasks.get() {
                Some(open_tasks) => overdue_severity(open_tasks, clock),
                None => Severity::Normal,
            },
            ..StatusLook::default()
        };
        status_glyph(
            self.node_glyph(),
            self.state.indicator().recovery.shown_look(look, clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: CaldavInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, Infallible> {
        ControlledValue::Uncontrolled(NodeValue::from(input.tasks).view(config, |open_tasks| {
            match open_tasks.overdue_task_count(clock.local()) {
                0 => Space::new().into(),
                overdue_count => {
                    panel_figures(&config.theme.font, overdue_count.to_string()).into()
                }
            }
        }))
    }

    fn reading_changed(
        &mut self,
        input: CaldavInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<Infallible>> {
        match input.tasks.get() {
            Some(found) => {
                self.state
                    .indicator_mut()
                    .observed(overdue_severity(found, clock), config, clock)
            }
            None => NodeAction::None,
        }
    }
}
