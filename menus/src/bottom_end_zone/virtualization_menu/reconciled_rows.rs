use std::{borrow::Cow, collections::BTreeMap};

use sottomano_surfaces::indicator_group_identity::NodeName;

use crate::group_indicators::node_tree::{GroupState, IndicatorState, RestoredStates};

pub fn reconciled_rows<Row, Record>(
    mut previous: BTreeMap<String, Row>,
    records: impl IntoIterator<Item = Record>,
    group: &GroupState,
    restored: &RestoredStates,
    record_name: impl Fn(&Record) -> String,
    kept: impl Fn(Row, Record) -> Row,
    created: impl Fn(Record, IndicatorState) -> Row,
) -> BTreeMap<String, Row> {
    records
        .into_iter()
        .fold(BTreeMap::new(), |mut rows, record| {
            let name = record_name(&record);
            let row = match previous.remove(&name) {
                Some(kept_row) => kept(kept_row, record),
                None => {
                    let mut state = IndicatorState::from(
                        group.row_key(NodeName::Named(Cow::Owned(name.clone()))),
                    );
                    restored.prepare(&mut state, &group.setting());
                    created(record, state)
                }
            };
            rows.insert(name, row);
            rows
        })
}
