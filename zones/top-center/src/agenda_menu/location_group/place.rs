use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use situo_location_proxy::{FixOrigin, GeoCoordinates, LocationUpdate, NearestPlace};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, NodeValue, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::{DisplayUnit, Quantity},
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::{Source, weather::situo_location_fix::LocationUpdateSource};
use sottomano_toml_config::Config;
use uom::si::length::kilometer;

use super::{LocationGroup, estimate_accuracy::deciding_source_glyph};

const OPENSTREETMAP_ZOOM: u8 = 15;

pub struct PlaceIndicator<'view> {
    pub location: &'view LocationUpdate,
}

impl From<&PlaceIndicator<'_>> for SectionBody {
    fn from(place_indicator: &PlaceIndicator<'_>) -> Self {
        let position = place_indicator.location.fix.position;
        SectionBody::from(dictionary_table(
            place_indicator
                .location
                .fix
                .place
                .iter()
                .flat_map(place_rows)
                .chain([
                    LabeledValue::new("Latitude", Quantity::angle(position.latitude).decimals(4)),
                    LabeledValue::new("Longitude", Quantity::angle(position.longitude).decimals(4)),
                    LabeledValue::new("Source", origin_label(&place_indicator.location.fix.origin)),
                ])
                .chain(map_rows(position)),
        ))
    }
}

#[derive(Debug, Clone, Copy)]
enum MapService {
    GoogleMaps,
    OpenStreetMap,
}

impl MapService {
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

fn place_rows(place: &NearestPlace) -> [LabeledValue; 3] {
    [
        LabeledValue::new("Nearest place", place.name.as_str()),
        LabeledValue::new("Country", place.country.as_str()),
        LabeledValue::new(
            "Distance",
            Quantity::measured(place.distance.get::<kilometer>(), DisplayUnit::Kilometer, 2),
        ),
    ]
}

fn map_rows(position: GeoCoordinates) -> [LabeledValue; 2] {
    let latitude = position.latitude_degrees();
    let longitude = position.longitude_degrees();
    [MapService::GoogleMaps, MapService::OpenStreetMap].map(|service| {
        LabeledValue::new(
            service.name(),
            ValueCell::BrandedLink {
                label: format!("{latitude:.5}, {longitude:.5}"),
                url: service.url(position),
                glyph: service.glyph(),
            },
        )
    })
}

pub struct PlaceFix {
    pub state: ChildState,
    pub sections: BTreeMap<PlaceFixSection, SectionNode<PlaceFix>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlaceFixSection {
    Place,
}

impl Default for PlaceFix {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                PlaceFixSection::Place,
                SectionNode::<PlaceFix>::listed(
                    LocationUpdateSource::NAME,
                    |_node, input, _config, _clock| {
                        input.section(|fix| SectionBody::from(&PlaceIndicator { location: fix }))
                    },
                ),
            )]),
        }
    }
}

impl Display for PlaceFix {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Place")
    }
}

impl Index<PlaceFixSection> for PlaceFix {
    type Output = SectionNode<PlaceFix>;

    fn index(&self, section: PlaceFixSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for PlaceFix {
    type ChildKey = PlaceFixSection;
    type Child = SectionNode<PlaceFix>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent LatestSourceValue<LocationUpdateSource>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = PlaceFixSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<LocationGroup> for PlaceFix {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &LatestSourceValue<LocationUpdateSource>, _clock: Clock) -> Presence {
        NodeValue::from(input)
            .unlisted_while_missing()
            .presence(|_| Presence::Listed)
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::MapPin(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: &'node LatestSourceValue<LocationUpdateSource>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, Infallible> {
        let glyph = match input.get().map(|fix| &fix.fix.origin) {
            Some(FixOrigin::Manual) => Phosphor::MapPinLine(Weight::Regular).into(),
            Some(FixOrigin::Pinned) => Phosphor::PushPin(Weight::Regular).into(),
            Some(FixOrigin::Estimated(estimate)) => {
                deciding_source_glyph(estimate.decided_by).into()
            }
            None => self.node_glyph(),
        };
        glyph.view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: &'node LatestSourceValue<LocationUpdateSource>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, Infallible> {
        ControlledValue::Uncontrolled(NodeValue::from(input).unlisted_while_missing().view(
            config,
            |fix| match &fix.fix.place {
                Some(place) if !place.name.is_empty() => {
                    panel_text(&config.theme.font, place.name.clone()).into()
                }
                Some(_) | None => Space::new().into(),
            },
        ))
    }
}
