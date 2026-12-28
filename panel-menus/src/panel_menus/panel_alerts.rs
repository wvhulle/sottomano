use std::collections::HashMap;

use sottomano_panel_nodes::{
    group_indicators::node_tree::NodeAlerts, panel_zones::row_alert_lines::RowAlertLines,
};
use sottomano_surfaces::{
    hover_cards::hover_card_body::shown_hover_card::AlertWatch,
    node_paths::IndicatorPath,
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
    watch: AlertWatch,
}

#[derive(Default)]
pub struct PanelAlerts {
    pub row_lines: RowAlertLines,
    toasts_by_row: HashMap<IndicatorPath, RowToasts>,
}

impl PanelAlerts {
    pub fn record(&mut self, alerts: NodeAlerts<PanelMenusMessage>) {
        if alerts.toasts.ongoing_toasts.is_empty() && alerts.toasts.changes.is_empty() {
            self.toasts_by_row.remove(&alerts.path);
        } else {
            self.toasts_by_row.insert(
                alerts.path.clone(),
                RowToasts {
                    toasts: alerts.toasts,
                    panel_pin: alerts.panel_pin,
                    watch: alerts.watch,
                },
            );
        }
        self.row_lines.record(alerts.path, alerts.lines);
    }

    pub fn record_panel_pin(&mut self, indicator: &IndicatorPath, panel_pin: ToastPanelPin) {
        if let Some(row) = self.toasts_by_row.get_mut(indicator) {
            row.panel_pin = panel_pin;
        }
    }

    pub fn record_watch(&mut self, indicator: &IndicatorPath, watch: AlertWatch) {
        if let Some(row) = self.toasts_by_row.get_mut(indicator) {
            row.watch = watch;
        }
        self.row_lines.record_watch(indicator, watch);
    }

    #[must_use]
    pub fn toasts(&self) -> ToastRequests<IndicatorGroupInteraction> {
        self.toasts_by_row
            .iter()
            .filter(|(_, row)| row.watch == AlertWatch::Watched)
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

#[cfg(test)]
mod tests {
    use sottomano_panel_nodes::group_indicators::{
        indicator_alert::NodeAlert,
        node_tree::{GroupState, IndicatorState, NodeAction, ToastingState, WatchSetting},
    };
    use sottomano_surfaces::{
        background_runtime::clock::Clock,
        hover_cards::hover_card_body::shown_hover_card::AlertWatch,
        indicator_group_key::NodeName,
        indicator_keys::compute_indicators::ComputeIndicatorKey,
        node_paths::{IndicatorPath, hardware_paths::HardwareIndicatorPath},
        notification_toasts::ongoing_toast::SeverityToast,
    };
    use sottomano_toml_config::{Config, severity::Severity};

    use super::PanelAlerts;
    use crate::panel_menus::menu_routing::PanelMenusMessage;

    const ROW_NAME: NodeName = NodeName::fixed("Toasting row");

    fn unwatched_row() -> ToastingState {
        ToastingState {
            indicator: IndicatorState::default(),
            watch: WatchSetting::Unset,
            default_watch: AlertWatch::Unwatched,
        }
    }

    fn recorded_trouble(row: &mut ToastingState) -> PanelAlerts {
        let group = GroupState::default();
        let alert = NodeAlert::new(
            Severity::Critical,
            SeverityToast::new(Severity::Critical, "Row in trouble"),
        );
        let config = Config::default();
        let clock = Clock::real();
        let raised = row
            .raised(alert, &ROW_NAME, &config, clock, &group)
            .addressed(
                &IndicatorPath::from(HardwareIndicatorPath::Compute(ComputeIndicatorKey::CpuLoad)),
                &config,
                clock,
            )
            .map(PanelMenusMessage::Shared);
        let NodeAction::Batch(actions) = raised else {
            panic!("raising an alert batches its toasts with the recovery expiry");
        };
        let mut panel_alerts = PanelAlerts::default();
        for action in actions {
            if let NodeAction::Alerts(alerts) = action {
                panel_alerts.record(alerts);
            }
        }
        panel_alerts
    }

    #[test]
    fn toasts_of_a_switched_off_bell_are_held_back() {
        let panel_alerts = recorded_trouble(&mut unwatched_row());
        assert!(panel_alerts.toasts().ongoing_toasts.is_empty());
    }

    #[test]
    fn switching_the_bell_on_shows_the_held_toast_without_a_new_reading() {
        let mut row = unwatched_row();
        let mut panel_alerts = recorded_trouble(&mut row);
        panel_alerts.record_watch(
            &IndicatorPath::from(HardwareIndicatorPath::Compute(ComputeIndicatorKey::CpuLoad)),
            AlertWatch::Watched,
        );
        assert_eq!(panel_alerts.toasts().ongoing_toasts.len(), 1);
        let alert_lines =
            panel_alerts
                .row_lines
                .row_lines(&IndicatorPath::from(HardwareIndicatorPath::Compute(
                    ComputeIndicatorKey::CpuLoad,
                )));
        assert!(
            alert_lines
                .iter()
                .all(|alert_line| alert_line.watch == AlertWatch::Watched)
        );
    }

    #[test]
    fn switching_the_bell_off_hides_the_toast_at_once() {
        let mut row = unwatched_row();
        let mut panel_alerts = recorded_trouble(&mut row);
        panel_alerts.record_watch(
            &IndicatorPath::from(HardwareIndicatorPath::Compute(ComputeIndicatorKey::CpuLoad)),
            AlertWatch::Watched,
        );
        panel_alerts.record_watch(
            &IndicatorPath::from(HardwareIndicatorPath::Compute(ComputeIndicatorKey::CpuLoad)),
            AlertWatch::Unwatched,
        );
        assert!(panel_alerts.toasts().ongoing_toasts.is_empty());
    }
}
