pub mod hover_card_figure_payloads;
pub mod hover_card_source_delivery;

use std::{
    fmt::{Debug, Formatter, Result as FmtResult},
    rc::Rc,
};

use corredo::data_tables::GroupedTable;
use iced::{Element, alignment::Horizontal};
use sottomano_toml_config::severity::Severity;

use self::hover_card_source_delivery::SourceDelivery;
use crate::hover_cards::{
    PopupMessage,
    hover_card_content::HoverCardContent,
    keyed_record_table::{
        ColumnHeading, TableColumns, TableRecord, column_record_table, grouped_record_table,
    },
    value_cells::{LabeledValue, ValueCell},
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
    Delivery(SourceDelivery),
    ShellBuilt,
}

#[derive(Debug, Clone)]
pub struct Section {
    pub title: &'static str,
    pub badge: SectionBadge,
    pub body: SectionBody,
}

impl Section {
    #[must_use]
    pub fn source_state(
        source_name: &'static str,
        delivery: SourceDelivery,
        detail: impl Into<String>,
    ) -> Self {
        let content = match delivery {
            SourceDelivery::Loading => {
                SectionContent::Drawn(SectionWidget::drawn(|card: &HoverCardContent<'_>| {
                    card.loading_placeholder()
                }))
            }
            SourceDelivery::Delivered(_) | SourceDelivery::Failed => {
                SectionContent::Paragraph(detail.into())
            }
        };
        Section {
            title: source_name,
            badge: SectionBadge::Delivery(delivery),
            body: SectionBody {
                caption: Caption::Uncaptioned,
                content,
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
