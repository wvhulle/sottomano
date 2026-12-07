use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use situo_client::{FixOrigin, GeoCoordinates, LocationUpdate, NearestPlace};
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
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_toml_config::Config;
use uom::si::length::kilometer;

use super::estimate_accuracy::deciding_source_glyph;
use crate::group_indicators::{
    node_tree::{
        HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, NodeValue,
        PanelItem, PanelNode, PlacedReading,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

const OPENSTREETMAP_ZOOM: u8 = 15;

pub struct PlaceIndicator<'view> {
    pub location: &'view LocationUpdate,
}

impl PlaceIndicator<'_> {
    pub fn hover_card(&self) -> Vec<Section> {
        let position = self.location.fix.position;
        vec![
            place_section(self.location.fix.place.as_ref()),
            Section::new(
                "Position",
                dictionary_table([
                    LabeledValue::new("Latitude", Quantity::angle(position.latitude).decimals(4)),
                    LabeledValue::new("Longitude", Quantity::angle(position.longitude).decimals(4)),
                    LabeledValue::new("Source", origin_label(&self.location.fix.origin)),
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

pub struct PlaceFix {
    pub state: IndicatorState,
}

impl PlaceFix {}

impl PanelNode for PlaceFix {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, SubscribedSnapshot<LocationUpdate>>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, SubscribedSnapshot<LocationUpdate>>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            location: &'node SubscribedSnapshot<LocationUpdate>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(location)
                .unlisted_while_missing()
                .view(config, |fix| match &fix.fix.place {
                    Some(place) if !place.name.is_empty() => {
                        panel_text(&config.theme.font, place.name.clone()).into()
                    }
                    Some(_) | None => Space::new().into(),
                })
        }

        fn icon_view<'node>(
            config: &Config,
            location: &SubscribedSnapshot<LocationUpdate>,
        ) -> Element<'node, NodeStateMessage> {
            let glyph = match location.get().map(|fix| &fix.fix.origin) {
                Some(FixOrigin::Manual) => Phosphor::MapPinLine(Weight::Regular),
                Some(FixOrigin::Pinned) => Phosphor::PushPin(Weight::Regular),
                Some(FixOrigin::Estimated(estimate)) => deciding_source_glyph(estimate.decided_by),
                None => Phosphor::MapPin(Weight::Regular),
            };
            IconGlyph::from(glyph).view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, input.reading))
                    .value(value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config, input.reading))
                .value(value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}

impl HoverCarded for PlaceFix {
    type CardInput<'input> = PlacedReading<'input, SubscribedSnapshot<LocationUpdate>>;

    fn name(&self) -> NodeName {
        NodeName::fixed("Place")
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let location = input.reading;
        let sections = 'sections: {
            let Some(fix) = location.get() else {
                break 'sections Vec::new();
            };
            location.hover_card_with(PlaceIndicator { location: fix }.hover_card())
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
