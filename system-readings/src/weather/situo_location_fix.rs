use futures::{Stream, StreamExt, TryStreamExt};
use situo_location_proxy::{GeoCoordinates, LocationUpdate, location_updates};

use super::Error;
use crate::{ReadCadence, Source, system_protocol_clients::dbus_desktop_buses::SystemBus};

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

#[derive(Debug, Clone, Hash)]
pub struct LocationUpdateSource {
    pub system_bus: SystemBus,
}

impl Source for LocationUpdateSource {
    type Value = LocationUpdate;
    type SourceError = Error;

    const NAME: &'static str = "Location";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<LocationUpdate, Self::SourceError>> + Send + 'static {
        let system_bus = self.system_bus;
        location_updates(system_bus.connection)
            .map_err(Error::from)
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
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
