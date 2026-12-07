use std::num::NonZeroUsize;

use chrono::{DateTime, Local, NaiveDate};
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Section, SectionTitle, dictionary_table, headed_grouped_table,
            hover_card_source_delivery::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource,
    caldav_tasks_events::{
        caldav_open_tasks::OpenTaskList,
        caldav_server_provider::CaldavProvider,
        caldav_task_query::{OpenTask, PriorityBand, TaskDeadline, TaskDueStatus, TaskProgress},
        nextcloud_web_links::NextcloudWebRoot,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::upcoming_events::{event_date_cell, event_time_cell, linked_title, nextcloud_app_link};
use crate::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode, Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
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

fn open_tasks_hover_card(open_tasks: &OpenTaskList, clock: Clock) -> Vec<Section> {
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
    let other_rows: Vec<LabeledValue> = (without_deadline > 0)
        .then(|| LabeledValue::new("Without deadline", Quantity::count(without_deadline)))
        .into_iter()
        .chain(nextcloud_app_link(
            "open Tasks",
            provider,
            NextcloudWebRoot::tasks_app,
        ))
        .collect();
    let mut sections = Vec::new();
    if !rows.is_empty() {
        sections.push(Section::new(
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
        ));
    }
    if !other_rows.is_empty() {
        sections.push(Section::new("Other tasks", dictionary_table(other_rows)));
    }
    sections
}

pub struct OpenTasks {
    pub tasks: SubscribedSnapshot<OpenTaskList>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum OpenTasksMessage {
    Tasks(Box<SnapshotFetch<OpenTaskList>>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for OpenTasksMessage {
    fn from(message: NodeStateMessage) -> Self {
        OpenTasksMessage::State(message)
    }
}

impl OpenTasks {
    #[must_use]
    pub fn presence(&self, configured: Presence) -> Presence {
        match (NodeValue::from(&self.tasks), configured) {
            (NodeValue::Missing(_), Presence::Unlisted) => Presence::Unlisted,
            (NodeValue::Missing(cause), Presence::Listed) => cause.presence(),
            (NodeValue::Fresh(open_tasks) | NodeValue::Stale(open_tasks), _)
                if open_tasks.tasks.is_empty() =>
            {
                Presence::Unlisted
            }
            (NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless, _) => {
                Presence::Listed
            }
        }
    }

    fn overdue_severity(&self, open_tasks: &OpenTaskList, clock: Clock) -> Severity {
        match open_tasks.overdue_task_count(clock.local()) {
            0 => Severity::Normal,
            _ => Severity::Warning,
        }
    }

    fn alert(&self, open_tasks: &OpenTaskList, clock: Clock) -> NodeAlert<OpenTasksMessage> {
        NodeAlert::from(self.overdue_severity(open_tasks, clock))
    }

    fn icon_view<'node>(&self, config: &Config, clock: Clock) -> Element<'node, OpenTasksMessage> {
        let look = StatusLook {
            severity: match self.tasks.get() {
                Some(open_tasks) => self.overdue_severity(open_tasks, clock),
                None => Severity::Normal,
            },
            ..StatusLook::default()
        };
        status_glyph(
            IconGlyph::from(Phosphor::ListChecks(Weight::Regular)),
            look,
            config.theme.font.icon_size_px,
        )
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, OpenTasksMessage> {
        NodeValue::from(&self.tasks).view(config, |open_tasks| {
            match open_tasks.overdue_task_count(clock.local()) {
                0 => Space::new().into(),
                overdue_count => panel_text(&config.theme.font, overdue_count.to_string()).into(),
            }
        })
    }
}

impl PanelNode for OpenTasks {
    type Message = OpenTasksMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, OpenTasksMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, clock))
                    .value(self.value_view(config, clock))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, clock))
                .value(self.value_view(config, clock))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, clock),
        }
    }

    fn update(
        &mut self,
        message: OpenTasksMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<OpenTasksMessage> {
        match message {
            OpenTasksMessage::Tasks(delivery) => {
                self.tasks.receive(*delivery, clock);
                match self.tasks.get() {
                    Some(found) => self.state.raised(
                        self.alert(found, clock),
                        &self.name(),
                        config,
                        clock,
                        parent_state,
                    ),
                    None => NodeAction::None,
                }
            }
            OpenTasksMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for OpenTasks {
    fn name(&self) -> NodeName {
        NodeName::fixed(OpenTaskList::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            self.tasks
                .sections_described_by(|open_tasks| open_tasks_hover_card(open_tasks, clock))
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
