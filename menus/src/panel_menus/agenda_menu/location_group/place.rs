use situo_client::{FixOrigin, GeoCoordinates, NearestPlace};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::{DisplayUnit, Quantity},
};
use sottomano_system_readings::weather::situo_location_fix::Location;
use sottomano_toml_config::Config;
use uom::si::length::kilometer;

use super::{LocationGroup, LocationInteraction, LocationMessage};
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Refresh},
    },
    panel_menus::agenda_menu::location_group::estimate_accuracy::deciding_source_glyph,
};

const OPENSTREETMAP_ZOOM: u8 = 15;

pub struct PlaceIndicator<'view> {
    pub location: &'view Location,
}

impl PlaceIndicator<'_> {
    pub fn hover_card(&self) -> Vec<Section> {
        let position = self.location.geo.position;
        vec![
            place_section(self.location.geo.place.as_ref()),
            Section::new(
                "Position",
                dictionary_table([
                    LabeledValue::new("Latitude", Quantity::angle(position.latitude).decimals(4)),
                    LabeledValue::new("Longitude", Quantity::angle(position.longitude).decimals(4)),
                    LabeledValue::new("Source", origin_label(&self.location.geo.origin)),
                ]),
            ),
            map_section(position),
        ]
    }
}

#[derive(Debug, Clone, Copy)]
enum MapService {
    GoogleMaps,
    OpenStreetMap,
}

impl MapService {
    const ALL: [Self; 2] = [Self::GoogleMaps, Self::OpenStreetMap];

    const fn name(self) -> &'static str {
        match self {
            Self::GoogleMaps => "Google Maps",
            Self::OpenStreetMap => "OpenStreetMap",
        }
    }

    fn glyph(self) -> IconGlyph {
        match self {
            Self::GoogleMaps => SimpleIcon::GoogleMaps.into(),
            Self::OpenStreetMap => SimpleIcon::OpenStreetMap.into(),
        }
    }

    fn url(self, position: GeoCoordinates) -> String {
        let latitude = position.latitude_degrees();
        let longitude = position.longitude_degrees();
        match self {
            Self::GoogleMaps => {
                format!(
                    "https://www.google.com/maps/search/?api=1&query={latitude:.6},{longitude:.6}"
                )
            }
            Self::OpenStreetMap => format!(
                "https://www.openstreetmap.org/?mlat={latitude:.6}&mlon={longitude:.6}#map={OPENSTREETMAP_ZOOM}/{latitude:.6}/{longitude:.6}"
            ),
        }
    }
}

const fn origin_label(origin: &FixOrigin) -> &'static str {
    match origin {
        FixOrigin::Manual => "Configured",
        FixOrigin::Pinned => "Pinned",
        FixOrigin::Estimated(_) => "BeaconDB",
    }
}

fn place_section(place: Option<&NearestPlace>) -> Section {
    Section::new(
        "Nearest place",
        dictionary_table(place.into_iter().flat_map(|place| {
            [
                LabeledValue::new("Name", place.name.as_str()),
                LabeledValue::new("Country", place.country.as_str()),
                LabeledValue::new(
                    "Distance",
                    Quantity::measured(
                        place.distance.get::<kilometer>(),
                        DisplayUnit::Kilometer,
                        2,
                    ),
                ),
            ]
        })),
    )
}

fn map_section(position: GeoCoordinates) -> Section {
    let latitude = position.latitude_degrees();
    let longitude = position.longitude_degrees();
    Section::new(
        "Map",
        dictionary_table(MapService::ALL.map(|service| {
            LabeledValue::new(
                service.name(),
                ValueCell::BrandedLink {
                    label: format!("{latitude:.5}, {longitude:.5}"),
                    url: service.url(position),
                    glyph: service.glyph(),
                },
            )
        })),
    )
}

pub struct PlaceFix<'model> {
    pub location_group: &'model LocationGroup,
}

impl<'model> PanelNode<'model> for PlaceFix<'model> {
    type Message = LocationMessage;
    type Interaction = LocationInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Place")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(
            match self
                .location_group
                .location
                .get()
                .map(|location| &location.geo.origin)
            {
                Some(FixOrigin::Manual) => Phosphor::MapPinLine(Weight::Regular),
                Some(FixOrigin::Pinned) => Phosphor::PushPin(Weight::Regular),
                Some(FixOrigin::Estimated(estimate)) => deciding_source_glyph(estimate.decided_by),
                None => Phosphor::MapPin(Weight::Regular),
            }
            .into(),
        )
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let Some(location) = self.location_group.location.get() else {
            return Vec::new();
        };
        self.location_group
            .location
            .hover_card_with(PlaceIndicator { location }.hover_card())
    }
}

impl<'model> Indicator<'model> for PlaceFix<'model> {
    type Reading = Location;

    fn reading(&self) -> Held<'model, Location> {
        Held::from(&self.location_group.location).unlisted_while_absent()
    }

    fn readout(
        &self,
        location: &'model Location,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match &location.geo.place {
                Some(place) if !place.name.is_empty() => ReadoutLabel::Labeled(place.name.clone()),
                Some(_) | None => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<LocationMessage, LocationInteraction> {
        Refresh::Interaction(LocationInteraction::LookUpAgain)
    }
}
