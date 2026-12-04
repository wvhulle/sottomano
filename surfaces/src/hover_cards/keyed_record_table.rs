use corredo::data_tables::{self as generic_table, GroupedTable, TableRow};
use sottomano_toml_config::severity::Severity;

use crate::hover_cards::value_cells::ValueCell;

pub type ColumnHeading = generic_table::ColumnHeading<'static>;
pub type TableColumns = generic_table::TableColumns<'static>;
pub type RecordCells = generic_table::RecordCells<ValueCell, Severity>;
pub type KeyedTableRow = TableRow<ValueCell, Severity>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRecord<const COLUMNS: usize> {
    pub key: ValueCell,
    cells: [ValueCell; COLUMNS],
    level: Severity,
}

impl<const COLUMNS: usize> TableRecord<COLUMNS> {
    pub fn with_cells(key: impl Into<ValueCell>, cells: [ValueCell; COLUMNS]) -> Self {
        Self {
            key: key.into(),
            cells,
            level: Severity::Normal,
        }
    }

    #[must_use]
    pub fn level(self, level: Severity) -> Self {
        Self { level, ..self }
    }
}

impl TableRecord<1> {
    pub fn new(key: impl Into<ValueCell>, value: impl Into<ValueCell>) -> Self {
        Self::with_cells(key, [value.into()])
    }

    #[must_use]
    pub fn value(&self) -> &ValueCell {
        let [value] = &self.cells;
        value
    }
}

impl<const COLUMNS: usize> From<TableRecord<COLUMNS>> for RecordCells {
    fn from(record: TableRecord<COLUMNS>) -> Self {
        RecordCells::new(record.key, record.cells, record.level)
    }
}

pub fn record_cells<const COLUMNS: usize>(
    records: impl IntoIterator<Item: Into<TableRecord<COLUMNS>>>,
) -> impl Iterator<Item = RecordCells> {
    records
        .into_iter()
        .map(|record| RecordCells::from(record.into()))
}

pub fn column_record_table<const COLUMNS: usize>(
    columns: TableColumns,
    records: impl IntoIterator<Item: Into<TableRecord<COLUMNS>>>,
) -> GroupedTable<'static, ValueCell, Severity> {
    GroupedTable::new(columns, record_cells(records))
}

pub fn grouped_record_table<const COLUMNS: usize>(
    columns: TableColumns,
    groups: impl IntoIterator<Item: IntoIterator<Item: Into<TableRecord<COLUMNS>>>>,
) -> GroupedTable<'static, ValueCell, Severity> {
    GroupedTable::grouped(
        columns,
        groups
            .into_iter()
            .map(|group| record_cells(group).collect()),
    )
}
