use situo_client::{BeaconDbEstimate, CellRadio, FixOrigin, ServingCell};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::weather::situo_location_fix::Location;
use sottomano_toml_config::Config;

use super::{LocationGroup, LocationInteraction, LocationMessage};
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
};

pub struct RadioIndicator<'view> {
    pub estimate: &'view BeaconDbEstimate,
}

impl RadioIndicator<'_> {
    pub fn hover_card(&self) -> Vec<Section> {
        vec![
            observations_section(self.estimate),
            held_back_access_points_section(self.estimate),
            serving_cells_section(self.estimate),
        ]
    }
}

const fn cell_radio_label(cell_radio: CellRadio) -> &'static str {
    match cell_radio {
        CellRadio::Gsm => "GSM",
        CellRadio::Wcdma => "WCDMA",
        CellRadio::Lte => "LTE",
        CellRadio::Nr => "NR",
    }
}

fn observations_section(estimate: &BeaconDbEstimate) -> Section {
    Section::new(
        SectionTitle::captioned(
            "Observations",
            "What the Wi-Fi scan and the modems reported, and what was sent to BeaconDB.",
        ),
        dictionary_table({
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
        }),
    )
}

fn held_back_access_points_section(estimate: &BeaconDbEstimate) -> Section {
    Section::new(
        SectionTitle::captioned(
            "Held-back access points",
            "Access points situo did not send, by reason.",
        ),
        dictionary_table({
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
        }),
    )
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

fn serving_cells_section(estimate: &BeaconDbEstimate) -> Section {
    let records: Vec<TableRecord<4>> = estimate
        .serving_cells
        .iter()
        .map(serving_cell_record)
        .collect();
    Section::new(
        SectionTitle::captioned("Serving cells", "Cells sent to BeaconDB."),
        headed_table(
            [
                ColumnHeading::titled("MCC"),
                ColumnHeading::titled("MNC"),
                ColumnHeading::titled("Area"),
                ColumnHeading::titled("Cell ID"),
            ],
            records,
        ),
    )
}

pub struct RadioEstimate<'model> {
    pub location_group: &'model LocationGroup,
}

impl<'model> PanelNode<'model> for RadioEstimate<'model> {
    type Message = LocationMessage;
    type Interaction = LocationInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Radio")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Broadcast(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let Some(FixOrigin::Estimated(estimate)) = self
            .location_group
            .location
            .get()
            .map(|location| &location.geo.origin)
        else {
            return Vec::new();
        };
        self.location_group
            .location
            .hover_card_with(RadioIndicator { estimate }.hover_card())
    }
}

impl<'model> Indicator<'model> for RadioEstimate<'model> {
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
        let observations = estimate.observations;
        IndicatorReadout {
            label: ReadoutLabel::Labeled(format!(
                "{}/{} APs",
                observations.access_points_submitted, observations.access_points_seen
            )),
            ..IndicatorReadout::default()
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<LocationMessage, LocationInteraction> {
        Refresh::Interaction(LocationInteraction::LookUpAgain)
    }
}
