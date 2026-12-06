use iced::alignment::Horizontal;
use situo_client::{
    BeaconDbEstimate, DecidingSource, FixOrigin, GeoCoordinates, RadioSource, SourceLookup,
    SourceLookupOutcome,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::weather::situo_location_fix::Location;
use sottomano_toml_config::Config;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{
        angle::radian,
        f64::Length,
        length::{kilometer, meter},
    },
};

use super::{LocationGroup, LocationInteraction, LocationMessage};
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
};

const MEAN_EARTH_RADIUS_KILOMETRES: f64 = 6371.0;

pub struct EstimateIndicator<'view> {
    pub estimate: &'view BeaconDbEstimate,
    pub published: GeoCoordinates,
}

impl EstimateIndicator<'_> {
    pub fn hover_card(&self) -> Vec<Section> {
        vec![
            estimate_section(self.estimate),
            source_lookups_section(self.estimate, self.published),
        ]
    }
}

pub const fn deciding_source_glyph(deciding_source: DecidingSource) -> Phosphor {
    match deciding_source {
        DecidingSource::Radio(RadioSource::Wifi) => Phosphor::WifiHigh(Weight::Regular),
        DecidingSource::Radio(RadioSource::Cell) | DecidingSource::CellAreaFallback => {
            Phosphor::CellTower(Weight::Regular)
        }
        DecidingSource::IpAddressFallback => Phosphor::GlobeSimple(Weight::Regular),
        DecidingSource::Undetermined => Phosphor::MapPin(Weight::Regular),
    }
}

const fn deciding_source_label(deciding_source: DecidingSource) -> &'static str {
    match deciding_source {
        DecidingSource::Radio(RadioSource::Wifi) => "Wi-Fi access points",
        DecidingSource::Radio(RadioSource::Cell) => "Serving cell",
        DecidingSource::CellAreaFallback => "Cell location area",
        DecidingSource::IpAddressFallback => "IP address",
        DecidingSource::Undetermined => "Undetermined",
    }
}

const fn radio_source_label(radio_source: RadioSource) -> &'static str {
    match radio_source {
        RadioSource::Wifi => "Wi-Fi",
        RadioSource::Cell => "Cell",
    }
}

fn great_circle_distance(from: GeoCoordinates, to: GeoCoordinates) -> Length {
    let from_latitude = from.latitude.get::<radian>();
    let to_latitude = to.latitude.get::<radian>();
    let half_latitude_change = (to_latitude - from_latitude) / 2.0;
    let half_longitude_change = (to.longitude - from.longitude).get::<radian>() / 2.0;
    let haversine = half_latitude_change.sin().powi(2)
        + from_latitude.cos() * to_latitude.cos() * half_longitude_change.sin().powi(2);
    let central_angle_radians = 2.0 * haversine.sqrt().min(1.0).asin();
    Length::new::<kilometer>(MEAN_EARTH_RADIUS_KILOMETRES * central_angle_radians)
}

fn source_lookup_record(source_lookup: &SourceLookup, published: GeoCoordinates) -> TableRecord<3> {
    let source = radio_source_label(source_lookup.source);
    match source_lookup.outcome {
        SourceLookupOutcome::Located(position_estimate) => TableRecord::with_cells(
            source,
            [
                "located".into(),
                Quantity::distance(position_estimate.accuracy).into(),
                Quantity::distance(great_circle_distance(published, position_estimate.position))
                    .into(),
            ],
        ),
        SourceLookupOutcome::LocatedByCellArea(position_estimate) => TableRecord::with_cells(
            source,
            [
                "cell area".into(),
                Quantity::distance(position_estimate.accuracy).into(),
                Quantity::distance(great_circle_distance(published, position_estimate.position))
                    .into(),
            ],
        ),
        SourceLookupOutcome::NotInDatabase => TableRecord::with_cells(
            source,
            ["not in BeaconDB".into(), ValueCell::Blank, ValueCell::Blank],
        ),
        SourceLookupOutcome::Failed => TableRecord::with_cells(
            source,
            ["lookup failed".into(), ValueCell::Blank, ValueCell::Blank],
        ),
    }
}

fn source_lookups_section(estimate: &BeaconDbEstimate, published: GeoCoordinates) -> Section {
    let records: Vec<TableRecord<3>> = estimate
        .source_lookups
        .iter()
        .map(|source_lookup| source_lookup_record(source_lookup, published))
        .collect();
    Section::new(
        SectionTitle::captioned(
            "Source lookups",
            "What each radio source looks up to on its own at BeaconDB.",
        ),
        headed_table(
            [
                ColumnHeading::titled("Outcome").align_x(Horizontal::Left),
                ColumnHeading::titled("Accuracy"),
                ColumnHeading::titled("Off by"),
            ],
            records,
        ),
    )
}

fn estimate_section(estimate: &BeaconDbEstimate) -> Section {
    Section::new(
        SectionTitle::captioned("BeaconDB answer", "How BeaconDB placed you."),
        dictionary_table([
            LabeledValue::new("Decided by", deciding_source_label(estimate.decided_by)),
            LabeledValue::new("Accuracy", Quantity::distance(estimate.accuracy)),
        ]),
    )
}

pub struct EstimateAccuracy<'model> {
    pub location_group: &'model LocationGroup,
}

impl<'model> PanelNode<'model> for EstimateAccuracy<'model> {
    type Message = LocationMessage;
    type Interaction = LocationInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Estimate")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Crosshair(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let Some(location) = self.location_group.location.get() else {
            return Vec::new();
        };
        let FixOrigin::Estimated(estimate) = &location.geo.origin else {
            return Vec::new();
        };
        self.location_group.location.hover_card_with(
            EstimateIndicator {
                estimate,
                published: location.geo.position,
            }
            .hover_card(),
        )
    }
}

impl<'model> Indicator<'model> for EstimateAccuracy<'model> {
    type Reading = Location;

    fn reading(&self) -> Held<'model, Location> {
        Held::from(&self.location_group.location).unlisted_while_absent()
    }

    fn listed(&self, location: &'model Location) -> Presence {
        match location.geo.origin {
            FixOrigin::Estimated(_) => Presence::Listed,
            FixOrigin::Manual | FixOrigin::Pinned => Presence::Unlisted,
        }
    }

    fn readout(
        &self,
        location: &'model Location,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let FixOrigin::Estimated(estimate) = &location.geo.origin else {
            return IndicatorReadout::default();
        };
        IndicatorReadout {
            label: ReadoutLabel::Labeled(format!(
                "{:.0}",
                estimate.accuracy.into_format_args(meter, Abbreviation)
            )),
            ..IndicatorReadout::default()
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<LocationMessage, LocationInteraction> {
        Refresh::Interaction(LocationInteraction::LookUpAgain)
    }
}
