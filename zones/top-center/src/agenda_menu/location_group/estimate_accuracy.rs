use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, alignment::Horizontal, widget::Space};
use situo_location_proxy::{
    DecidingSource, FixOrigin, GeoCoordinates, LocationUpdate, RadioSource, SourceLookup,
    SourceLookupOutcome,
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, NodeValue, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::themed_text::panel_figures,
};
use sottomano_system_readings::{Source, weather::situo_location_fix::LocationUpdateSource};
use sottomano_toml_config::Config;
use uom::{fmt::DisplayStyle::Abbreviation, si::length::meter};

use super::LocationGroup;

pub struct SourceLookups {
    pub origin: FixOrigin,
    pub published: GeoCoordinates,
}

impl From<&LocationUpdate> for SourceLookups {
    fn from(location: &LocationUpdate) -> Self {
        SourceLookups {
            origin: location.fix.origin.clone(),
            published: location.fix.position,
        }
    }
}

const NOT_ESTIMATED: &str = "the position does not come from a radio estimate";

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

fn source_lookup_record(source_lookup: &SourceLookup, published: GeoCoordinates) -> TableRecord<3> {
    let source = radio_source_label(source_lookup.source);
    match source_lookup.outcome {
        SourceLookupOutcome::Located(position_estimate) => TableRecord::with_cells(
            source,
            [
                "located".into(),
                Quantity::distance(position_estimate.accuracy).into(),
                Quantity::distance(published.geodesic_distance(position_estimate.position)).into(),
            ],
        ),
        SourceLookupOutcome::LocatedByCellArea(position_estimate) => TableRecord::with_cells(
            source,
            [
                "cell area".into(),
                Quantity::distance(position_estimate.accuracy).into(),
                Quantity::distance(published.geodesic_distance(position_estimate.position)).into(),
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

fn source_lookups_section(lookups: &SourceLookups) -> SectionBody {
    let FixOrigin::Estimated(estimate) = &lookups.origin else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph(NOT_ESTIMATED.into()),
        };
    };
    let published = lookups.published;
    if estimate.source_lookups.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no per-source lookups".into()),
        };
    }
    let records: Vec<TableRecord<3>> = estimate
        .source_lookups
        .iter()
        .map(|source_lookup| source_lookup_record(source_lookup, published))
        .collect();
    SectionBody {
        caption: Caption::Captioned(
            "What each radio source looks up to on its own at BeaconDB.".into(),
        ),
        content: SectionContent::Table(headed_table(
            [
                ColumnHeading::titled("Outcome").align_x(Horizontal::Left),
                ColumnHeading::titled("Accuracy"),
                ColumnHeading::titled("Off by"),
            ],
            records,
        )),
    }
}

fn beacondb_answer_section(location: &LocationUpdate) -> SectionBody {
    let FixOrigin::Estimated(estimate) = &location.fix.origin else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph(NOT_ESTIMATED.into()),
        };
    };
    SectionBody {
        caption: Caption::Captioned("How BeaconDB placed you.".into()),
        content: SectionContent::Table(dictionary_table([
            LabeledValue::new("Decided by", deciding_source_label(estimate.decided_by)),
            LabeledValue::new("Accuracy", Quantity::distance(estimate.accuracy)),
        ])),
    }
}

pub struct EstimateAccuracy {
    pub state: ChildState,
    pub sections: BTreeMap<EstimateAccuracySection, SectionNode<EstimateAccuracy>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EstimateAccuracySection {
    BeaconDbAnswer,
    SourceLookups,
}

impl Default for EstimateAccuracy {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    EstimateAccuracySection::BeaconDbAnswer,
                    SectionNode::<EstimateAccuracy>::listed(
                        LocationUpdateSource::NAME,
                        |_node, input, _config, _clock| input.section(beacondb_answer_section),
                    ),
                ),
                (
                    EstimateAccuracySection::SourceLookups,
                    SectionNode::<EstimateAccuracy>::listed(
                        "Source lookups",
                        |_node, input, _config, _clock| {
                            input.section(|update| {
                                source_lookups_section(&SourceLookups::from(update))
                            })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for EstimateAccuracy {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Estimate")
    }
}

impl Index<EstimateAccuracySection> for EstimateAccuracy {
    type Output = SectionNode<EstimateAccuracy>;

    fn index(&self, section: EstimateAccuracySection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for EstimateAccuracy {
    type ChildKey = EstimateAccuracySection;
    type Child = SectionNode<EstimateAccuracy>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent LatestSourceValue<LocationUpdateSource>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = EstimateAccuracySection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<LocationGroup> for EstimateAccuracy {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &LatestSourceValue<LocationUpdateSource>, _clock: Clock) -> Presence {
        NodeValue::from(input)
            .unlisted_while_missing()
            .presence(|fix| match fix.fix.origin {
                FixOrigin::Estimated(_) => Presence::Listed,
                FixOrigin::Manual | FixOrigin::Pinned => Presence::Unlisted,
            })
    }

    fn icon<'node>(
        &'node self,
        _input: &'node LatestSourceValue<LocationUpdateSource>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, Infallible> {
        IconGlyph::from(Phosphor::Crosshair(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: &'node LatestSourceValue<LocationUpdateSource>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, Infallible> {
        ControlledValue::Uncontrolled(NodeValue::from(input).unlisted_while_missing().view(
            config,
            |fix| {
                match &fix.fix.origin {
                    FixOrigin::Estimated(estimate) => panel_figures(
                        &config.theme.font,
                        format!(
                            "{:.0}",
                            estimate.accuracy.into_format_args(meter, Abbreviation)
                        ),
                    )
                    .into(),
                    FixOrigin::Manual | FixOrigin::Pinned => Space::new().into(),
                }
            },
        ))
    }
}
