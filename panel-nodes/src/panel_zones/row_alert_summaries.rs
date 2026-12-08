use std::collections::HashMap;

use sottomano_surfaces::hover_cards::{
    IndicatorKey, hover_card_body::hover_card_source_delivery::AlertLine,
};
use sottomano_toml_config::severity::Severity;

use crate::group_menus::{
    group_menu_state::{GroupMenuTopic, family_topic},
    group_menu_view::TopicAlerts,
};

pub struct RowAlertSummary {
    pub severity: Severity,
    pub lines: Vec<AlertLine>,
}

#[derive(Default)]
pub struct RowAlertSummaries {
    by_row: HashMap<IndicatorKey, RowAlertSummary>,
}

impl RowAlertSummaries {
    pub fn record(&mut self, key: IndicatorKey, summary: RowAlertSummary) {
        if summary.severity == Severity::Normal && summary.lines.is_empty() {
            self.by_row.remove(&key);
        } else {
            self.by_row.insert(key, summary);
        }
    }

    #[must_use]
    pub fn topic(&self, topic: GroupMenuTopic) -> TopicAlerts {
        let topic_rows = self
            .by_row
            .iter()
            .filter(|(key, _)| family_topic(key.group.family) == topic)
            .map(|(_, summary)| summary);
        TopicAlerts {
            severity: topic_rows
                .clone()
                .map(|summary| summary.severity)
                .fold(Severity::Normal, Ord::max),
            lines: topic_rows
                .flat_map(|summary| summary.lines.clone())
                .collect(),
        }
    }

    #[must_use]
    pub fn row_lines(&self, key: &IndicatorKey) -> Vec<AlertLine> {
        self.by_row
            .get(key)
            .map_or_else(Vec::new, |summary| summary.lines.clone())
    }
}
