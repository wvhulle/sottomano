use std::time::Duration;

use futures::{Stream, StreamExt};
use serde::Deserialize;
use situo_location_proxy::GeoCoordinates;

use super::Error;
use crate::{
    PolledSource, Source,
    network_connectivity::internet_connectivity_gate,
    system_protocol_clients::{
        dbus_desktop_buses::{OnBus, SystemBus},
        http_json_client::HttpJsonClient,
    },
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

impl PollenSamples {
    fn grains_per_cubic_metre(&self, allergen: Allergen) -> Option<f64> {
        match allergen {
            Allergen::Alder => self.alder,
            Allergen::Birch => self.birch,
            Allergen::Grass => self.grass,
            Allergen::Mugwort => self.mugwort,
            Allergen::Olive => self.olive,
            Allergen::Ragweed => self.ragweed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Allergen {
    Alder,
    Birch,
    Grass,
    Mugwort,
    Olive,
    Ragweed,
}

impl Allergen {
    pub const ALL: [Allergen; 6] = [
        Allergen::Alder,
        Allergen::Birch,
        Allergen::Grass,
        Allergen::Mugwort,
        Allergen::Olive,
        Allergen::Ragweed,
    ];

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
            concentrations: Allergen::ALL
                .into_iter()
                .filter_map(|allergen| {
                    Some(AllergenConcentration {
                        allergen,
                        grains_per_cubic_metre: samples.grains_per_cubic_metre(allergen)?,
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

impl Source for Pollen {
    type SourceError = Error;
    type SourceInputs = OnBus<SystemBus, GeoCoordinates>;

    const NAME: &'static str = "Pollen";

    fn gate(
        inputs: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        internet_connectivity_gate::online_gate(inputs.bus.clone())
            .map(|access| access.map_err(Self::SourceError::from))
    }
}

impl PolledSource for Pollen {
    const POLL_PERIOD: Duration = POLLEN_POLLING;

    type PollState = HttpJsonClient;

    async fn poll(
        inputs: &Self::SourceInputs,
        http_client: &mut HttpJsonClient,
    ) -> Result<Self, Self::SourceError> {
        Self::poll(http_client, inputs.inputs).await
    }
}

impl Pollen {
    async fn poll(http_client: &HttpJsonClient, here: GeoCoordinates) -> Result<Self, Error> {
        let url = format!(
            "https://air-quality-api.open-meteo.com/v1/air-quality?latitude={}&longitude={}&current=alder_pollen,birch_pollen,grass_pollen,mugwort_pollen,olive_pollen,ragweed_pollen&timezone=auto",
            here.latitude_degrees(),
            here.longitude_degrees()
        );
        let air: AirQuality = http_client.get_json(&url, &[]).await?;
        Ok(Pollen::from(&air.current))
    }
}
