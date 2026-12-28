use std::time::Duration;

use futures::{Stream, StreamExt};
use serde::{Deserialize, Serialize};
use situo_location_proxy::GeoCoordinates;

use super::Error;
use crate::{
    PolledSource, ReadCadence, Source,
    network_connectivity::internet_connectivity_gate,
    source_loops::poll_loop,
    system_protocol_clients::{dbus_desktop_buses::SystemBus, http_json_client::HttpJsonClient},
};

const POLLEN_POLLING: Duration = Duration::from_mins(30);

#[derive(Deserialize)]
struct AirQuality {
    current: PollenSamples,
}

#[derive(Deserialize)]
pub struct PollenSamples {
    #[serde(rename = "alder_pollen")]
    alder: Option<f64>,
    #[serde(rename = "birch_pollen")]
    birch: Option<f64>,
    #[serde(rename = "grass_pollen")]
    grass: Option<f64>,
    #[serde(rename = "mugwort_pollen")]
    mugwort: Option<f64>,
    #[serde(rename = "olive_pollen")]
    olive: Option<f64>,
    #[serde(rename = "ragweed_pollen")]
    ragweed: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Allergen {
    Alder,
    Birch,
    Grass,
    Mugwort,
    Olive,
    Ragweed,
}

impl Allergen {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Allergen::Alder => "Alder",
            Allergen::Birch => "Birch",
            Allergen::Grass => "Grass",
            Allergen::Mugwort => "Mugwort",
            Allergen::Olive => "Olive",
            Allergen::Ragweed => "Ragweed",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AllergenConcentration {
    pub allergen: Allergen,
    pub grains_per_cubic_metre: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pollen {
    pub concentrations: Vec<AllergenConcentration>,
}

impl From<&PollenSamples> for Pollen {
    fn from(samples: &PollenSamples) -> Self {
        Self {
            concentrations: [
                (Allergen::Alder, samples.alder),
                (Allergen::Birch, samples.birch),
                (Allergen::Grass, samples.grass),
                (Allergen::Mugwort, samples.mugwort),
                (Allergen::Olive, samples.olive),
                (Allergen::Ragweed, samples.ragweed),
            ]
            .into_iter()
            .filter_map(|(allergen, sample)| {
                Some(AllergenConcentration {
                    allergen,
                    grains_per_cubic_metre: sample?,
                })
            })
            .collect(),
        }
    }
}

impl Pollen {
    #[must_use]
    pub fn concentration(&self, allergen: Allergen) -> Option<&AllergenConcentration> {
        self.concentrations
            .iter()
            .find(|concentration| concentration.allergen == allergen)
    }

    pub fn airborne(&self) -> impl Iterator<Item = &AllergenConcentration> {
        self.concentrations
            .iter()
            .filter(|concentration| concentration.grains_per_cubic_metre > 0.0)
    }
}

#[derive(Debug, Clone, Hash)]
pub struct PollenForecastSource {
    pub system_bus: SystemBus,
    pub geo_coordinates: GeoCoordinates,
}

impl Source for PollenForecastSource {
    type Value = Pollen;
    type SourceError = Error;

    const NAME: &'static str = "Pollen";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        internet_connectivity_gate::online_gate(self.system_bus.clone())
            .map(|access| access.map_err(Self::SourceError::from))
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for PollenForecastSource {
    const POLL_PERIOD: Duration = POLLEN_POLLING;

    type PollState = HttpJsonClient;

    async fn poll(&self, http_client: &mut HttpJsonClient) -> Result<Pollen, Self::SourceError> {
        let here = self.geo_coordinates;
        let url = format!(
            "https://air-quality-api.open-meteo.com/v1/air-quality?latitude={}&longitude={}&current=alder_pollen,birch_pollen,grass_pollen,mugwort_pollen,olive_pollen,ragweed_pollen&timezone=auto",
            here.latitude_degrees(),
            here.longitude_degrees()
        );
        let air: AirQuality = http_client.get_json(&url, &[]).await?;
        Ok(Pollen::from(&air.current))
    }
}
