use std::collections::HashMap;

use sottomano_panel_nodes::{
    group_indicators::node_tree::NodeAlerts,
    panel_zones::row_alert_summaries::{RowAlertSummaries, RowAlertSummary},
};
use sottomano_surfaces::{
    hover_cards::IndicatorKey,
    notification_toasts::{
        ongoing_toast::{ToastIndicatorControls, ToastPanelPin},
        toast_requests::ToastRequests,
    },
};

use crate::{
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::menu_routing::PanelMenusMessage,
};

struct RowToasts {
    toasts: ToastRequests<PanelMenusMessage>,
    panel_pin: ToastPanelPin,
}

#[derive(Default)]
pub struct PanelAlerts {
    pub summaries: RowAlertSummaries,
    toasts_by_row: HashMap<IndicatorKey, RowToasts>,
}

impl PanelAlerts {
    pub fn record(&mut self, alerts: NodeAlerts<PanelMenusMessage>) {
        if alerts.toasts.ongoing_toasts.is_empty() && alerts.toasts.changes.is_empty() {
            self.toasts_by_row.remove(&alerts.key);
        } else {
            self.toasts_by_row.insert(
                alerts.key.clone(),
                RowToasts {
                    toasts: alerts.toasts,
                    panel_pin: alerts.panel_pin,
                },
            );
        }
        self.summaries.record(
            alerts.key,
            RowAlertSummary {
                severity: alerts.severity,
                recovery: alerts.recovery,
                lines: alerts.lines,
            },
        );
    }

    pub fn record_panel_pin(&mut self, indicator: &IndicatorKey, panel_pin: ToastPanelPin) {
        if let Some(row) = self.toasts_by_row.get_mut(indicator) {
            row.panel_pin = panel_pin;
        }
    }

    #[must_use]
    pub fn toasts(&self) -> ToastRequests<IndicatorGroupInteraction> {
        self.toasts_by_row
            .iter()
            .map(|(indicator, row)| {
                row.toasts
                    .clone()
                    .with_indicator_controls(&ToastIndicatorControls::Controlled {
                        indicator: indicator.clone(),
                        panel_pin: row.panel_pin,
                    })
                    .map_messages(IndicatorGroupInteraction::PanelMenus)
            })
            .collect()
    }
}
