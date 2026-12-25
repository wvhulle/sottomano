use std::time::Duration;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::shown_hover_card::AlertWatch,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    notification_toasts::ongoing_toast::SeverityToast,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    AlertRecovery, GroupState, IndicatorState, NodeAction, NodeAlerts, NodeStateMessage, PinState,
    WatchSetting,
};
use crate::group_indicators::indicator_alert::{NodeAlert, ToastBell};

const ROW_NAME: NodeName = NodeName::fixed("Toasting row");

fn compute_group() -> GroupState {
    GroupState::from(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Compute))
}

fn row_with_bell(group: &GroupState, bell: ToastBell) -> IndicatorState {
    IndicatorState {
        bell,
        ..IndicatorState::from(group.row_key(&ROW_NAME))
    }
}

fn raised_alerts(
    row: &mut IndicatorState,
    group: &GroupState,
    severity: Severity,
) -> NodeAlerts<NodeStateMessage> {
    let alert = NodeAlert::new(
        severity,
        SeverityToast::new(Severity::Critical, "Row in trouble"),
    );
    let raised = row.raised(&alert, &ROW_NAME, &Config::default(), Clock::real(), group);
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
        ..compute_group()
    };
    let row = IndicatorState {
        pin: PinState::Pinned,
        ..row_with_bell(
            &group,
            ToastBell::Present {
                default_watch: AlertWatch::Unwatched,
            },
        )
    };
    assert_eq!(row.effective_watch(&group), AlertWatch::Unwatched);
}

#[test]
fn the_row_setting_outranks_the_group_which_outranks_the_default() {
    let mut group = compute_group();
    let mut row = row_with_bell(
        &group,
        ToastBell::Present {
            default_watch: AlertWatch::Watched,
        },
    );
    assert_eq!(row.effective_watch(&group), AlertWatch::Watched);
    group.watch = WatchSetting::Set(AlertWatch::Unwatched);
    assert_eq!(row.effective_watch(&group), AlertWatch::Unwatched);
    row.watch = WatchSetting::Set(AlertWatch::Watched);
    assert_eq!(row.effective_watch(&group), AlertWatch::Watched);
}

#[test]
fn a_row_without_a_bell_sends_no_toast() {
    let group = GroupState {
        watch: WatchSetting::Set(AlertWatch::Watched),
        ..compute_group()
    };
    let mut row = row_with_bell(&group, ToastBell::Absent);
    let alerts = raised_alerts(&mut row, &group, Severity::Critical);
    assert!(alerts.toasts.ongoing_toasts.is_empty());
    assert!(alerts.lines.is_empty());
}

#[test]
fn a_switched_on_bell_sends_the_toast() {
    let group = compute_group();
    let mut row = row_with_bell(
        &group,
        ToastBell::Present {
            default_watch: AlertWatch::Watched,
        },
    );
    let alerts = raised_alerts(&mut row, &group, Severity::Critical);
    assert_eq!(alerts.toasts.ongoing_toasts.len(), 1);
}

#[test]
fn a_row_without_a_bell_still_records_its_recovery() {
    let group = compute_group();
    let mut row = row_with_bell(&group, ToastBell::Absent);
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
