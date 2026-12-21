use std::sync::Arc;

use sottomano_panel_nodes::group_indicators::node_tree::Presence;
use sottomano_system_readings::{
    clamav_protection::lazaret_dbus_open_detections::OpenDetections,
    system_protocol_clients::dbus_desktop_buses::BusReadError,
};

use super::ClamavProtectionGroup;

#[test]
fn the_group_is_unlisted_while_lazaret_is_absent() {
    let mut protection_group = ClamavProtectionGroup::default();
    protection_group
        .detections
        .receive_pushed(Err(BusReadError::Absent));
    assert_eq!(protection_group.presence(), Presence::Unlisted);
    protection_group
        .detections
        .receive_pushed(Ok(Arc::new(OpenDetections {
            detections: Vec::new(),
        })));
    assert_eq!(protection_group.presence(), Presence::Listed);
}
