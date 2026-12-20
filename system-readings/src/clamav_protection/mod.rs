pub mod lazaret_dbus_latest_detection;
pub mod lazaret_dbus_protection_state;
pub mod lazaret_dbus_scan_progress;
pub mod lazaret_dbus_signature_freshness;
pub mod lazaret_dbus_unresolved_detections;

use futures::{Stream, StreamExt};
use protection_status_proxy::{BUS_NAME, StatusCallFailure};

use crate::{
    backing_service_availability::AvailabilityStreams,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus, name_owned},
};

impl From<StatusCallFailure> for BusReadError {
    fn from(call_failure: StatusCallFailure) -> Self {
        match call_failure {
            StatusCallFailure::StatusServiceUnavailable => BusReadError::Absent,
            StatusCallFailure::StatusServiceIncompatible(bus_error) => {
                BusReadError::UnexpectedReply(format!(
                    "{BUS_NAME}: incompatible protection status interface: {bus_error}"
                ))
            }
            StatusCallFailure::BusCallFailed(bus_error) => BusReadError::from(bus_error),
        }
    }
}

fn lazaret_followed_deliveries<Snapshot, PropertyValue, PropertyChanges>(
    session_bus: SessionBus,
    property_changes: fn(zbus::Connection) -> PropertyChanges,
    into_snapshot: fn(PropertyValue) -> Snapshot,
) -> impl Stream<Item = Result<Snapshot, BusReadError>> + Send + 'static
where
    PropertyChanges: Stream<Item = Result<PropertyValue, StatusCallFailure>> + Send + 'static,
    Snapshot: Send + 'static,
    PropertyValue: 'static,
{
    let session = session_bus.connection;
    name_owned(session.clone(), BUS_NAME).while_available(
        move || {
            property_changes(session.clone())
                .map(move |delivery| delivery.map(into_snapshot).map_err(BusReadError::from))
        },
        || Err(BusReadError::Absent),
    )
}
