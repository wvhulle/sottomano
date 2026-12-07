use std::time::Duration;

use futures::{Stream, TryStreamExt};
use situo_client::{FixOrigin, GeoCoordinates, LocationUpdate, location_updates};
use uom::si::time::second;

use super::Error;
use crate::{
    SnapshotFetch, SnapshotSource,
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForecastGrid {
    OpenMeteo,
    Buienradar,
}

impl ForecastGrid {
    const fn cell_size_degrees(self) -> f64 {
        match self {
            Self::OpenMeteo => 0.01,
            Self::Buienradar => 0.001,
        }
    }

    #[must_use]
    pub fn snapped(self, position: GeoCoordinates) -> GeoCoordinates {
        let cell_size = self.cell_size_degrees();
        let snap_degrees = |degrees: f64| (degrees / cell_size).round() * cell_size;
        GeoCoordinates::from_degrees(
            snap_degrees(position.latitude_degrees()),
            snap_degrees(position.longitude_degrees()),
        )
        .unwrap_or(position)
    }
}

impl SnapshotSource for LocationUpdate {
    type Error = Error;
    type StreamInputs = SystemBus;

    const NAME: &'static str = "Location";

    fn snapshot_stream(system_bus: SystemBus) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        location_updates(system_bus.connection).map_err(Error::from)
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        match self.fix.origin {
            FixOrigin::Manual | FixOrigin::Pinned => DeliveryCadence::LivePush,
            FixOrigin::Estimated(_) => {
                DeliveryCadence::LivePushWithRecheck(PeriodicPolling::every(
                    Duration::from_secs_f64(self.update_schedule.fallback_interval.get::<second>()),
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buienradar_keeps_a_300_metre_move_that_open_meteo_merges() {
        let station = GeoCoordinates::from_degrees(51.0361, 3.7104).unwrap();
        let three_hundred_metres_north = GeoCoordinates::from_degrees(51.0388, 3.7104).unwrap();
        assert_eq!(
            ForecastGrid::OpenMeteo.snapped(station),
            ForecastGrid::OpenMeteo.snapped(three_hundred_metres_north)
        );
        assert_ne!(
            ForecastGrid::Buienradar.snapped(station),
            ForecastGrid::Buienradar.snapped(three_hundred_metres_north)
        );
    }
}
