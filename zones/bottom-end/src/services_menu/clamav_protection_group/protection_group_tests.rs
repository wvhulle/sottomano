use std::{path::Path, time::SystemTime};

use protection_status_proxy::{DetectedFile, OpenDetection, SignatureName};
use sottomano_panel_nodes::group_indicators::node_tree::{
    AlertRecovery, GroupNode, NodeAction, NodeAlerts, Presence,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_keys::protection_indicators::ProtectionIndicatorKey,
    menu_handles::menu_group_keys::ServicesGroupKey,
};
use sottomano_system_readings::{
    clamav_protection::lazaret_dbus_open_detections::OpenDetections,
    system_protocol_clients::dbus_desktop_buses::BusReadError,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{ClamavProtectionGroup, ClamavProtectionMessage, protection_feeds::ProtectionDelivery};

fn first_alerts(
    action: NodeAction<ClamavProtectionMessage>,
) -> Vec<NodeAlerts<ClamavProtectionMessage>> {
    match action {
        NodeAction::Alerts(alerts) => vec![alerts],
        NodeAction::Batch(actions) => actions.into_iter().flat_map(first_alerts).collect(),
        _ => Vec::new(),
    }
}

fn reported_alerts(
    action: NodeAction<ClamavProtectionMessage>,
) -> NodeAlerts<ClamavProtectionMessage> {
    first_alerts(action)
        .into_iter()
        .next()
        .expect("a detections delivery always reports the row's toasts")
}

#[test]
fn the_group_is_unlisted_while_lazaret_is_absent() {
    let mut protection_group = ClamavProtectionGroup::default();
    let clock = Clock::real();
    protection_group
        .readings
        .detections
        .receive(Err(BusReadError::Absent), clock);
    assert_eq!(protection_group.readings.presence(), Presence::Unlisted);
    protection_group.readings.detections.receive(
        Ok(OpenDetections {
            detections: Vec::new(),
        }),
        clock,
    );
    assert_eq!(protection_group.readings.presence(), Presence::Listed);
}

#[test]
fn a_detection_toasts_until_it_is_resolved() {
    let mut protection_group = ClamavProtectionGroup::default();
    let config = Config::default();
    let clock = Clock::real();
    let deliver = |protection_group: &mut ClamavProtectionGroup, detections| {
        GroupNode::update(
            protection_group,
            &ServicesGroupKey::ClamavProtection,
            ClamavProtectionMessage::Delivered(ProtectionDelivery::Detections(Ok(
                OpenDetections { detections },
            ))),
            (),
            &config,
            clock,
        )
    };
    let _healthy_start = deliver(&mut protection_group, Vec::new());
    assert_eq!(
        protection_group[ProtectionIndicatorKey::UnresolvedDetections]
            .state()
            .indicator()
            .recovery,
        AlertRecovery::Untroubled
    );
    let detected = deliver(
        &mut protection_group,
        vec![OpenDetection {
            signature: SignatureName::from("Win.Test.EICAR_HDB-1".to_owned()),
            file: DetectedFile::from(Path::new("/tmp/eicar.com")),
            last_seen: SystemTime::from(clock.utc()),
        }],
    );
    assert_eq!(
        protection_group[ProtectionIndicatorKey::UnresolvedDetections]
            .state()
            .indicator()
            .recovery,
        AlertRecovery::Troubled
    );
    let severities: Vec<Severity> = reported_alerts(detected)
        .toasts
        .ongoing_toasts
        .iter()
        .map(|toast| toast.severity)
        .collect();
    assert_eq!(severities, [Severity::Critical]);
    let resolved = deliver(&mut protection_group, Vec::new());
    assert!(reported_alerts(resolved).toasts.ongoing_toasts.is_empty());
    assert_eq!(
        protection_group[ProtectionIndicatorKey::UnresolvedDetections]
            .state()
            .indicator()
            .recovery,
        AlertRecovery::Recovered {
            highlighted_until: clock.instant + config.menus.recovery_highlight
        }
    );
}
