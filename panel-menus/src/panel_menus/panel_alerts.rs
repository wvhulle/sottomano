use std::collections::HashMap;

use sottomano_panel_nodes::{
    group_indicators::node_tree::NodeAlerts,
    panel_zones::row_alert_summaries::{RowAlertSummaries, RowAlertSummary},
};
use sottomano_surfaces::{
    hover_cards::IndicatorKey, notification_toasts::toast_requests::ToastRequests,
};

use crate::{
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::menu_routing::PanelMenusMessage,
};

#[derive(Default)]
pub struct PanelAlerts {
    pub summaries: RowAlertSummaries,
    toasts_by_row: HashMap<IndicatorKey, ToastRequests<PanelMenusMessage>>,
}

impl PanelAlerts {
    pub fn record(&mut self, alerts: NodeAlerts<PanelMenusMessage>) {
        if alerts.toasts.ongoing_toasts.is_empty() && alerts.toasts.changes.is_empty() {
            self.toasts_by_row.remove(&alerts.key);
        } else {
            self.toasts_by_row.insert(alerts.key.clone(), alerts.toasts);
        }
        self.summaries.record(
            alerts.key,
            RowAlertSummary {
                severity: alerts.severity,
                lines: alerts.lines,
            },
        );
    }

    #[must_use]
    pub fn toasts(&self) -> ToastRequests<IndicatorGroupInteraction> {
        self.toasts_by_row
            .values()
            .map(|toasts| {
                toasts
                    .clone()
                    .map_messages(IndicatorGroupInteraction::PanelMenus)
            })
            .collect()
    }
}
