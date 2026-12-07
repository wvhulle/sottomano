use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, alignment::Horizontal, widget::Space};
use situo_client::{
    BeaconDbEstimate, DecidingSource, FixOrigin, GeoCoordinates, LocationUpdate, RadioSource,
    SourceLookup, SourceLookupOutcome,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Section, SectionTitle, dictionary_table, headed_table,
            hover_card_source_delivery::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_toml_config::Config;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{
        angle::radian,
        f64::Length,
        length::{kilometer, meter},
    },
};

use crate::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

const MEAN_EARTH_RADIUS_KILOMETRES: f64 = 6371.0;

pub struct EstimateIndicator<'view> {
    pub estimate: &'view BeaconDbEstimate,
    pub published: GeoCoordinates,
}

impl EstimateIndicator<'_> {
    pub fn hover_card(&self) -> Vec<Section> {
        let mut sections = vec![estimate_section(self.estimate)];
        if !self.estimate.source_lookups.is_empty() {
            sections.push(source_lookups_section(self.estimate, self.published));
        }
        sections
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

pub struct EstimateAccuracy {
    pub state: IndicatorState,
}

impl EstimateAccuracy {}

impl PanelNode for EstimateAccuracy {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent SubscribedSnapshot<LocationUpdate>;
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
            location: &'node SubscribedSnapshot<LocationUpdate>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(location)
                .unlisted_while_missing()
                .view(config, |fix| match &fix.fix.origin {
                    FixOrigin::Estimated(estimate) => panel_text(
                        &config.theme.font,
                        format!(
                            "{:.0}",
                            estimate.accuracy.into_format_args(meter, Abbreviation)
                        ),
                    )
                    .into(),
                    FixOrigin::Manual | FixOrigin::Pinned => Space::new().into(),
                })
        }

        fn icon_view<'node>(
            config: &Config,
            _location: &SubscribedSnapshot<LocationUpdate>,
        ) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::Crosshair(Weight::Regular))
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

impl CardedNode for EstimateAccuracy {
    fn name(&self) -> NodeName {
        NodeName::fixed("Estimate")
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let location = from_parent;
        let sections = 'sections: {
            let Some(fix) = location.get() else {
                break 'sections Vec::new();
            };
            let FixOrigin::Estimated(estimate) = &fix.fix.origin else {
                break 'sections Vec::new();
            };
            location.hover_card_with(
                EstimateIndicator {
                    estimate,
                    published: fix.fix.position,
                }
                .hover_card(),
            )
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
