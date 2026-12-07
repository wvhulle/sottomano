pub mod hover_card_figure_payloads;
pub mod hover_card_source_delivery;

use std::{
    fmt::{Debug, Formatter, Result as FmtResult},
    rc::Rc,
};

use corredo::data_tables::GroupedTable;
use iced::{Element, alignment::Horizontal};
use sottomano_toml_config::severity::Severity;

use self::hover_card_source_delivery::{SectionSource, SourceDelivery};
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

    pub fn paragraph(text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            draw: Rc::new(move |card: &HoverCardContent<'_>| card.paragraph(text.clone())),
        }
    }
}

impl From<SectionTable> for SectionWidget {
    fn from(table: SectionTable) -> Self {
        Self {
            draw: Rc::new(move |card: &HoverCardContent<'_>| {
                table.view(&card.record_table_style())
            }),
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

#[derive(Debug, Clone, PartialEq)]
pub enum SectionTitle {
    Bare(String),
    Captioned { title: String, caption: String },
}

impl SectionTitle {
    pub fn captioned(title: impl Into<String>, caption: impl Into<String>) -> Self {
        SectionTitle::Captioned {
            title: title.into(),
            caption: caption.into(),
        }
    }

    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            SectionTitle::Bare(title) | SectionTitle::Captioned { title, .. } => title,
        }
    }
}

impl From<&str> for SectionTitle {
    fn from(title: &str) -> Self {
        SectionTitle::Bare(title.to_owned())
    }
}

impl From<String> for SectionTitle {
    fn from(title: String) -> Self {
        SectionTitle::Bare(title)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineOverflow {
    #[default]
    Wrap,
    ScrollSideways,
}

#[derive(Debug, Clone)]
pub struct Section {
    pub title: SectionTitle,
    pub widget: SectionWidget,
    pub source: SectionSource,
    pub line_overflow: LineOverflow,
}

impl Section {
    pub fn new(widget: impl Into<SectionWidget>) -> Self {
        Self {
            title: SectionTitle::Bare(String::new()),
            widget: widget.into(),
            source: SectionSource::Local,
            line_overflow: LineOverflow::Wrap,
        }
    }

    #[must_use]
    pub fn titled(self, title: impl Into<String>) -> Self {
        let title = match self.title {
            SectionTitle::Bare(_) => SectionTitle::Bare(title.into()),
            SectionTitle::Captioned { caption, .. } => SectionTitle::Captioned {
                title: title.into(),
                caption,
            },
        };
        Self { title, ..self }
    }

    #[must_use]
    pub fn captioned(self, caption: impl Into<String>) -> Self {
        let title = SectionTitle::Captioned {
            title: self.title.text().to_owned(),
            caption: caption.into(),
        };
        Self { title, ..self }
    }

    #[must_use]
    pub fn line_overflow(self, line_overflow: LineOverflow) -> Self {
        Self {
            line_overflow,
            ..self
        }
    }

    #[must_use]
    pub fn stamped(self, source_name: &'static str, delivery: SourceDelivery) -> Self {
        Self {
            source: SectionSource::Snapshot {
                source_name,
                delivery,
            },
            ..self.titled(source_name)
        }
    }

    #[must_use]
    pub fn source_state(
        source_name: &'static str,
        delivery: SourceDelivery,
        detail: impl Into<String>,
    ) -> Self {
        let widget = match delivery {
            SourceDelivery::Loading => {
                SectionWidget::drawn(|card: &HoverCardContent<'_>| card.loading_placeholder())
            }
            SourceDelivery::Delivered(_) | SourceDelivery::Failed => {
                SectionWidget::paragraph(detail)
            }
        };
        Self::new(widget).stamped(source_name, delivery)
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
