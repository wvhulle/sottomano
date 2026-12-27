pub mod hover_card_figure_payloads;
pub mod shown_hover_card;

use std::{
    fmt::{Debug, Formatter, Result as FmtResult},
    rc::Rc,
    time::{Duration, Instant},
};

use corredo::data_tables::GroupedTable;
use gamepad_steer_proxy::controller_notes::ControllerNote;
use iced::{Element, alignment::Horizontal};
use sottomano_system_readings::ShellSource;
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    background_runtime::clock::Clock,
    hover_cards::{
        PopupMessage,
        hover_card_content::HoverCardContent,
        keyed_record_table::{
            ColumnHeading, TableColumns, TableRecord, column_record_table, grouped_record_table,
        },
        value_cells::{LabeledValue, ValueCell},
    },
};

pub type SectionTable = GroupedTable<'static, ValueCell, Severity>;

type DrawSection = dyn Fn(&HoverCardContent<'_>) -> Element<'static, PopupMessage>;

#[derive(Clone)]
pub struct SectionWidget {
    pub draw: Rc<DrawSection>,
}

impl SectionWidget {
    pub fn drawn(
        draw: impl Fn(&HoverCardContent<'_>) -> Element<'static, PopupMessage> + 'static,
    ) -> Self {
        Self {
            draw: Rc::new(draw),
        }
    }
}

impl Debug for SectionWidget {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter
            .debug_struct("SectionWidget")
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Caption {
    Uncaptioned,
    Captioned(String),
}

#[derive(Debug, Clone)]
pub enum SectionContent {
    Table(SectionTable),
    WideTable(SectionTable),
    Paragraph(String),
    Drawn(SectionWidget),
}

#[derive(Debug, Clone)]
pub struct SectionBody {
    pub caption: Caption,
    pub content: SectionContent,
}

impl From<SectionTable> for SectionBody {
    fn from(table: SectionTable) -> Self {
        SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Table(table),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionBadge {
    #[non_exhaustive]
    Poll {
        period: Duration,
        received_at: Instant,
    },
    #[non_exhaustive]
    Push,
    #[non_exhaustive]
    PushPoll {
        period: Duration,
        received_at: Instant,
    },
    #[non_exhaustive]
    ReadOnce,
    #[non_exhaustive]
    Expected,
    #[non_exhaustive]
    Loading,
    #[non_exhaustive]
    Unread,
    #[non_exhaustive]
    Failed,
    #[non_exhaustive]
    Shell,
}

#[derive(Debug, Clone)]
pub struct Section {
    pub(crate) title: &'static str,
    pub(crate) badge: SectionBadge,
    pub(crate) body: SectionBody,
}

impl Section {
    #[must_use]
    pub fn titled(self, title: &'static str) -> Self {
        Section { title, ..self }
    }

    pub(crate) fn sourced(title: &'static str, badge: SectionBadge, body: SectionBody) -> Self {
        Section { title, badge, body }
    }

    pub(crate) fn loading_source(source_name: &'static str) -> Self {
        Section {
            title: source_name,
            badge: SectionBadge::Loading,
            body: SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Drawn(SectionWidget::drawn(
                    |card: &HoverCardContent<'_>| card.loading_placeholder(),
                )),
            },
        }
    }

    pub(crate) fn unread_source(source_name: &'static str) -> Self {
        Section {
            title: source_name,
            badge: SectionBadge::Unread,
            body: SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Table(dictionary_table([])),
            },
        }
    }

    #[must_use]
    pub fn failed_source(source_name: &'static str, failure_text: String) -> Self {
        Section {
            title: source_name,
            badge: SectionBadge::Failed,
            body: SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph(failure_text),
            },
        }
    }

    #[must_use]
    pub fn shell<Origin: ShellSource>(
        title: &'static str,
        origin: &Origin,
        config: &Config,
        clock: Clock,
        describe: fn(&Origin, &Config, Clock) -> SectionBody,
    ) -> Self {
        Section {
            title,
            badge: SectionBadge::Shell,
            body: describe(origin, config, clock),
        }
    }

    #[must_use]
    pub fn shell_table(title: &'static str, table: SectionTable) -> Self {
        Section {
            title,
            badge: SectionBadge::Shell,
            body: SectionBody::from(table),
        }
    }

    #[must_use]
    pub fn note(title: &'static str, text: &'static str) -> Self {
        Section {
            title,
            badge: SectionBadge::Shell,
            body: SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph(text.to_owned()),
            },
        }
    }
}

pub fn dictionary_table(entries: impl IntoIterator<Item = LabeledValue>) -> SectionTable {
    column_record_table(TableColumns::Unheaded(vec![Horizontal::Left]), entries)
}

pub fn headed_table<const COLUMNS: usize>(
    headings: [ColumnHeading; COLUMNS],
    records: impl IntoIterator<Item: Into<TableRecord<COLUMNS>>>,
) -> SectionTable {
    column_record_table(TableColumns::Headed(headings.into()), records)
}

pub fn headed_grouped_table<const COLUMNS: usize>(
    headings: [ColumnHeading; COLUMNS],
    groups: impl IntoIterator<Item: IntoIterator<Item: Into<TableRecord<COLUMNS>>>>,
) -> SectionTable {
    grouped_record_table(TableColumns::Headed(headings.into()), groups)
}

impl From<ControllerNote> for Section {
    fn from(note: ControllerNote) -> Self {
        Section::note(note.title, note.body)
    }
}
