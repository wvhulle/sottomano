use std::time::Duration;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::shown_hover_card::AlertWatch,
    indicator_group_key::NodeName,
    indicator_keys::compute_indicators::ComputeIndicatorKey,
    node_paths::{IndicatorPath, hardware_paths::HardwareIndicatorPath},
    notification_toasts::ongoing_toast::SeverityToast,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    AlertRecovery, GroupState, IndicatorState, NodeAction, NodeAlerts, NodeStateChange,
    NodeStateMessage, PinState, ToastingState, WatchSetting,
};
use crate::{group_indicators::indicator_alert::NodeAlert, menu_update::ShellRequest};

const ROW_NAME: NodeName = NodeName::fixed("Toasting row");

fn toasting_row(default_watch: AlertWatch) -> ToastingState {
    ToastingState {
        indicator: IndicatorState::default(),
        watch: WatchSetting::Unset,
        default_watch,
    }
}

fn raised_alerts(
    row: &mut ToastingState,
    group: &GroupState,
    severity: Severity,
) -> NodeAlerts<NodeStateMessage> {
    let alert = NodeAlert::new(
        severity,
        SeverityToast::new(Severity::Critical, "Row in trouble"),
    );
    let config = Config::default();
    let clock = Clock::real();
    let raised = row
        .raised(alert, &ROW_NAME, &config, clock, group)
        .addressed(
            &IndicatorPath::Hardware(HardwareIndicatorPath::Compute(ComputeIndicatorKey::CpuLoad)),
            &config,
            clock,
        );
    let NodeAction::Batch(actions) = raised else {
        panic!("raising an alert batches its toasts with the recovery expiry");
    };
    actions
        .into_iter()
        .find_map(|action| match action {
            NodeAction::Alerts(alerts) => Some(alerts),
            _ => None,
        })
        .expect("raising an alert always reports the row's toasts")
}

#[test]
fn pinning_leaves_the_bell_off() {
    let group = GroupState {
        pin: PinState::Pinned,
        ..GroupState::default()
    };
    let mut row = toasting_row(AlertWatch::Unwatched);
    row.indicator.pin = PinState::Pinned;
    assert_eq!(row.effective_watch(&group), AlertWatch::Unwatched);
}

#[test]
fn the_row_setting_outranks_the_group_which_outranks_the_default() {
    let mut group = GroupState::default();
    let mut row = toasting_row(AlertWatch::Watched);
    assert_eq!(row.effective_watch(&group), AlertWatch::Watched);
    group.watch = WatchSetting::Set(AlertWatch::Unwatched);
    assert_eq!(row.effective_watch(&group), AlertWatch::Unwatched);
    row.watch = WatchSetting::Set(AlertWatch::Watched);
    assert_eq!(row.effective_watch(&group), AlertWatch::Watched);
}

#[test]
fn a_switched_off_bell_still_reports_its_toast_as_unwatched() {
    let group = GroupState::default();
    let mut row = toasting_row(AlertWatch::Unwatched);
    let alerts = raised_alerts(&mut row, &group, Severity::Critical);
    assert_eq!(alerts.watch, AlertWatch::Unwatched);
    assert_eq!(alerts.toasts.ongoing_toasts.len(), 1);
}

#[test]
fn switching_the_bell_tells_the_shell_at_once() {
    let group = GroupState::default();
    let mut row = toasting_row(AlertWatch::Unwatched);
    let switched: NodeAction<NodeStateMessage> = row.update(
        &IndicatorPath::Hardware(HardwareIndicatorPath::Compute(ComputeIndicatorKey::CpuLoad)),
        NodeStateMessage::Change(NodeStateChange::SetWatch(AlertWatch::Watched)),
        &group,
    );
    let NodeAction::Batch(actions) = switched else {
        panic!("switching the bell batches the save with the shell request");
    };
    assert!(actions.iter().any(|action| matches!(
        action,
        NodeAction::Shell(ShellRequest::AlertWatchChanged {
            watch: AlertWatch::Watched,
            ..
        })
    )));
}

#[test]
fn a_switched_on_bell_sends_the_toast() {
    let group = GroupState::default();
    let mut row = toasting_row(AlertWatch::Watched);
    let alerts = raised_alerts(&mut row, &group, Severity::Critical);
    assert_eq!(alerts.watch, AlertWatch::Watched);
    assert_eq!(alerts.toasts.ongoing_toasts.len(), 1);
}

#[test]
fn a_row_without_a_bell_still_records_its_recovery() {
    let mut row = IndicatorState::default();
    let config = Config::default();
    let clock = Clock::real();
    let _troubled: NodeAction<NodeStateMessage> = row.observed(Severity::Warning, &config, clock);
    assert_eq!(row.recovery, AlertRecovery::Troubled);
    let _recovered: NodeAction<NodeStateMessage> = row.observed(Severity::Normal, &config, clock);
    assert!(config.menus.recovery_highlight > Duration::ZERO);
    assert_eq!(
        row.recovery,
        AlertRecovery::Recovered {
            highlighted_until: clock.instant + config.menus.recovery_highlight
        }
    );
}
