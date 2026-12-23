use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use situo_location_proxy::{BeaconDbEstimate, CellRadio, FixOrigin, LocationUpdate, ServingCell};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, NodeValue,
    PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, headed_table,
            shown_hover_card::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_figures},
};
use sottomano_system_readings::weather::situo_location_fix::LocationUpdateSource;
use sottomano_toml_config::Config;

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
    pub state: IndicatorState,
}

impl PanelNode for RadioEstimate {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<LocationUpdateSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            location: &'node LatestSourceValue<LocationUpdateSource>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(location)
                .unlisted_while_missing()
                .view(config, |fix| match &fix.fix.origin {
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
                })
        }

        fn icon_view<'node>(
            config: &Config,
            _location: &LatestSourceValue<LocationUpdateSource>,
        ) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::Broadcast(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, from_parent))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, from_parent))
                .value(value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for RadioEstimate {
    fn name(&self) -> NodeName {
        NodeName::fixed("Radio")
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let location = from_parent;
        let sections = [
            location.titled_section("Radio observations", |location_value| {
                observations_section(&RadioObservations::from(location_value))
            }),
            location.titled_section("Held-back access points", |location_value| {
                held_back_access_points_section(&HeldBackAccessPoints::from(location_value))
            }),
            location.titled_section("Serving cells", |location_value| {
                serving_cells_section(&ServingCells::from(location_value))
            }),
        ];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
