use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use situo_location_proxy::{BeaconDbEstimate, CellRadio, FixOrigin, LocationUpdate, ServingCell};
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
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::themed_text::panel_figures,
};
use sottomano_system_readings::weather::situo_location_fix::LocationUpdateSource;
use sottomano_toml_config::Config;

use super::LocationGroup;

pub struct RadioObservations {
    pub origin: FixOrigin,
}

impl From<&LocationUpdate> for RadioObservations {
    fn from(location: &LocationUpdate) -> Self {
        RadioObservations {
            origin: location.fix.origin.clone(),
        }
    }
}

pub struct HeldBackAccessPoints {
    pub origin: FixOrigin,
}

impl From<&LocationUpdate> for HeldBackAccessPoints {
    fn from(location: &LocationUpdate) -> Self {
        HeldBackAccessPoints {
            origin: location.fix.origin.clone(),
        }
    }
}

pub struct ServingCells {
    pub origin: FixOrigin,
}

impl From<&LocationUpdate> for ServingCells {
    fn from(location: &LocationUpdate) -> Self {
        ServingCells {
            origin: location.fix.origin.clone(),
        }
    }
}

fn radio_estimate(origin: &FixOrigin) -> Option<&BeaconDbEstimate> {
    match origin {
        FixOrigin::Estimated(estimate) => Some(estimate),
        FixOrigin::Manual | FixOrigin::Pinned => None,
    }
}

const NOT_ESTIMATED: &str = "the position does not come from a radio estimate";

const fn cell_radio_label(cell_radio: CellRadio) -> &'static str {
    match cell_radio {
        CellRadio::Gsm => "GSM",
        CellRadio::Wcdma => "WCDMA",
        CellRadio::Lte => "LTE",
        CellRadio::Nr => "NR",
    }
}

fn observations_section(observed: &RadioObservations) -> SectionBody {
    let Some(estimate) = radio_estimate(&observed.origin) else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph(NOT_ESTIMATED.into()),
        };
    };
    SectionBody {
        caption: Caption::Captioned(
            "What the Wi-Fi scan and the modems reported, and what was sent to BeaconDB.".into(),
        ),
        content: SectionContent::Table(dictionary_table({
            let observations = estimate.observations;
            [
                LabeledValue::new(
                    "Access points seen",
                    Quantity::count(observations.access_points_seen),
                ),
                LabeledValue::new(
                    "Access points sent",
                    Quantity::count(observations.access_points_submitted),
                ),
                LabeledValue::new("Cells seen", Quantity::count(observations.cells_seen)),
                LabeledValue::new("Cells sent", Quantity::count(observations.cells_submitted)),
            ]
        })),
    }
}

fn held_back_access_points_section(held_back: &HeldBackAccessPoints) -> SectionBody {
    let Some(estimate) = radio_estimate(&held_back.origin) else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph(NOT_ESTIMATED.into()),
        };
    };
    SectionBody {
        caption: Caption::Captioned("Access points situo did not send, by reason.".into()),
        content: SectionContent::Table(dictionary_table({
            let exclusions = estimate.observations.access_point_exclusions;
            [
                LabeledValue::new("Phone hotspot", Quantity::count(exclusions.mobile_hotspot)),
                LabeledValue::new("Hidden", Quantity::count(exclusions.hidden)),
                LabeledValue::new("Opted out", Quantity::count(exclusions.opted_out)),
                LabeledValue::new(
                    "Below the two-AP minimum",
                    Quantity::count(exclusions.below_lookup_minimum),
                ),
            ]
        })),
    }
}

fn serving_cell_record(serving_cell: &ServingCell) -> TableRecord<4> {
    TableRecord::with_cells(
        cell_radio_label(serving_cell.radio),
        [
            serving_cell.mobile_country_code.to_string().into(),
            format!("{:02}", serving_cell.mobile_network_code).into(),
            format!("{:#x}", serving_cell.location_area_code).into(),
            format!("{:#x}", serving_cell.cell_id).into(),
        ],
    )
}

fn serving_cells_section(serving: &ServingCells) -> SectionBody {
    let Some(estimate) = radio_estimate(&serving.origin) else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph(NOT_ESTIMATED.into()),
        };
    };
    if estimate.serving_cells.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no cells were sent".into()),
        };
    }
    let records: Vec<TableRecord<4>> = estimate
        .serving_cells
        .iter()
        .map(serving_cell_record)
        .collect();
    SectionBody {
        caption: Caption::Captioned("Cells sent to BeaconDB.".into()),
        content: SectionContent::Table(headed_table(
            [
                ColumnHeading::titled("MCC"),
                ColumnHeading::titled("MNC"),
                ColumnHeading::titled("Area"),
                ColumnHeading::titled("Cell ID"),
            ],
            records,
        )),
    }
}

pub struct RadioEstimate {
    pub state: ChildState,
    pub sections: BTreeMap<RadioEstimateSection, SectionNode<RadioEstimate>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RadioEstimateSection {
    Observations,
    HeldBackAccessPoints,
    ServingCells,
}

impl Default for RadioEstimate {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    RadioEstimateSection::Observations,
                    SectionNode::<RadioEstimate>::listed(
                        "Radio observations",
                        |_node, input, _config, _clock| {
                            input.section(|update| {
                                observations_section(&RadioObservations::from(update))
                            })
                        },
                    ),
                ),
                (
                    RadioEstimateSection::HeldBackAccessPoints,
                    SectionNode::<RadioEstimate>::listed(
                        "Held-back access points",
                        |_node, input, _config, _clock| {
                            input.section(|update| {
                                held_back_access_points_section(&HeldBackAccessPoints::from(update))
                            })
                        },
                    ),
                ),
                (
                    RadioEstimateSection::ServingCells,
                    SectionNode::<RadioEstimate>::listed(
                        "Serving cells",
                        |_node, input, _config, _clock| {
                            input.section(|update| {
                                serving_cells_section(&ServingCells::from(update))
                            })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for RadioEstimate {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Radio")
    }
}

impl Index<RadioEstimateSection> for RadioEstimate {
    type Output = SectionNode<RadioEstimate>;

    fn index(&self, section: RadioEstimateSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for RadioEstimate {
    type ChildKey = RadioEstimateSection;
    type Child = SectionNode<RadioEstimate>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent LatestSourceValue<LocationUpdateSource>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = RadioEstimateSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<LocationGroup> for RadioEstimate {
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
        IconGlyph::from(Phosphor::Broadcast(Weight::Regular))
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
                            "{}/{} APs",
                            estimate.observations.access_points_submitted,
                            estimate.observations.access_points_seen
                        ),
                    )
                    .into(),
                    FixOrigin::Manual | FixOrigin::Pinned => Space::new().into(),
                }
            },
        ))
    }
}
