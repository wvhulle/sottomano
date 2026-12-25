use std::collections::HashMap;

use sottomano_surfaces::hover_cards::{
    IndicatorKey,
    hover_card_body::shown_hover_card::{AlertLine, AlertWatch},
};

use crate::group_menus::group_menu_state::{GroupMenuTopic, family_topic};

#[derive(Default)]
pub struct RowAlertLines {
    by_row: HashMap<IndicatorKey, Vec<AlertLine>>,
}

impl RowAlertLines {
    pub fn record(&mut self, key: IndicatorKey, lines: Vec<AlertLine>) {
        if lines.is_empty() {
            self.by_row.remove(&key);
        } else {
            self.by_row.insert(key, lines);
        }
    }

    pub fn record_watch(&mut self, key: &IndicatorKey, watch: AlertWatch) {
        for alert_line in self.by_row.get_mut(key).into_iter().flatten() {
            alert_line.watch = watch;
        }
    }

    #[must_use]
    pub fn topic_lines(&self, topic: GroupMenuTopic) -> Vec<AlertLine> {
        self.by_row
            .iter()
            .filter(|(key, _)| family_topic(key.group.family) == topic)
            .flat_map(|(_, lines)| lines.clone())
            .collect()
    }

    #[must_use]
    pub fn row_lines(&self, key: &IndicatorKey) -> Vec<AlertLine> {
        self.by_row.get(key).cloned().unwrap_or_default()
    }
}
