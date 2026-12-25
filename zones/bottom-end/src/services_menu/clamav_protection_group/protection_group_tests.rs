use std::{path::Path, time::SystemTime};

use protection_status_proxy::{DetectedFile, OpenDetection, SignatureName};
use sottomano_panel_nodes::group_indicators::node_tree::{AlertRecovery, Presence};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::{
    clamav_protection::lazaret_dbus_open_detections::OpenDetections,
    system_protocol_clients::dbus_desktop_buses::BusReadError,
};
use sottomano_toml_config::Config;

use super::{ClamavProtectionGroup, protection_feeds::ProtectionDelivery};

#[test]
fn the_group_is_unlisted_while_lazaret_is_absent() {
    let mut protection_group = ClamavProtectionGroup::default();
    let clock = Clock::real();
    protection_group
        .detections
        .receive(Err(BusReadError::Absent), clock);
    assert_eq!(protection_group.presence(), Presence::Unlisted);
    protection_group.detections.receive(
        Ok(OpenDetections {
            detections: Vec::new(),
        }),
        clock,
    );
    assert_eq!(protection_group.presence(), Presence::Listed);
}

#[test]
fn a_resolved_detection_is_shown_as_recovered() {
    let mut protection_group = ClamavProtectionGroup::default();
    let config = Config::default();
    let clock = Clock::real();
    let deliver = |protection_group: &mut ClamavProtectionGroup, detections| {
        protection_group.receive_delivery(
            ProtectionDelivery::Detections(Ok(OpenDetections { detections })),
            &config,
            clock,
        )
    };
    let _healthy_start = deliver(&mut protection_group, Vec::new());
    assert_eq!(
        protection_group.unresolved_detections.state.recovery,
        AlertRecovery::Untroubled
    );
    let _detected = deliver(
        &mut protection_group,
        vec![OpenDetection {
            signature: SignatureName::from("Win.Test.EICAR_HDB-1".to_owned()),
            file: DetectedFile::from(Path::new("/tmp/eicar.com")),
            last_seen: SystemTime::from(clock.utc()),
        }],
    );
    assert_eq!(
        protection_group.unresolved_detections.state.recovery,
        AlertRecovery::Troubled
    );
    let _resolved = deliver(&mut protection_group, Vec::new());
    assert_eq!(
        protection_group.unresolved_detections.state.recovery,
        AlertRecovery::Recovered {
            highlighted_until: clock.instant + config.menus.recovery_highlight
        }
    );
}
