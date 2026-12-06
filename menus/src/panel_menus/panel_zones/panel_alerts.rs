use std::collections::HashMap;

use sottomano_surfaces::{
    hover_cards::{IndicatorKey, hover_card_body::hover_card_source_delivery::AlertLine},
    notification_toasts::toast_requests::ToastRequests,
};
use sottomano_toml_config::severity::Severity;

use crate::{
    group_indicators::{
        indicator_group_interaction::IndicatorGroupInteraction, node_tree::NodeAlerts,
    },
    group_menus::{
        group_menu_state::{GroupMenuTopic, family_topic},
        group_menu_view::TopicAlerts,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

#[derive(Default)]
pub struct PanelAlerts {
    by_row: HashMap<IndicatorKey, NodeAlerts<PanelMenusMessage>>,
}

impl PanelAlerts {
    pub fn record(&mut self, alerts: NodeAlerts<PanelMenusMessage>) {
        if alerts.severity == Severity::Normal
            && alerts.toasts.ongoing_toasts.is_empty()
            && alerts.toasts.changes.is_empty()
            && alerts.lines.is_empty()
        {
            self.by_row.remove(&alerts.key);
        } else {
            self.by_row.insert(alerts.key.clone(), alerts);
        }
    }

    #[must_use]
    pub fn topic(&self, topic: GroupMenuTopic) -> TopicAlerts {
        let topic_rows = self
            .by_row
            .values()
            .filter(|alerts| family_topic(alerts.key.group.family) == topic);
        TopicAlerts {
            severity: topic_rows
                .clone()
                .map(|alerts| alerts.severity)
                .fold(Severity::Normal, Ord::max),
            lines: topic_rows.flat_map(|alerts| alerts.lines.clone()).collect(),
        }
    }

    #[must_use]
    pub fn row_lines(&self, key: &IndicatorKey) -> Vec<AlertLine> {
        self.by_row
            .get(key)
            .map_or_else(Vec::new, |alerts| alerts.lines.clone())
    }

    #[must_use]
    pub fn toasts(&self) -> ToastRequests<IndicatorGroupInteraction> {
        self.by_row
            .values()
            .map(|alerts| {
                alerts
                    .toasts
                    .clone()
                    .map_messages(IndicatorGroupInteraction::PanelMenus)
            })
            .collect()
    }
}
