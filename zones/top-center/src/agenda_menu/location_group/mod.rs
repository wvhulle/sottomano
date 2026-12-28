use std::{
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::location_indicators::LocationIndicatorKey,
};
use sottomano_system_readings::weather::situo_location_fix::LocationUpdateSource;
use sottomano_toml_config::Config;

use self::{
    estimate_accuracy::EstimateAccuracy, location_source::LocationSource,
    location_updates::LocationUpdates, place::PlaceFix, radio_estimate::RadioEstimate,
};

mod estimate_accuracy;
mod location_source;
mod location_updates;
mod place;
mod radio_estimate;

const LOCATION_GLYPH: IconGlyph = IconGlyph::Phosphor(Phosphor::MapPin(Weight::Regular));

pub struct LocationGroup {
    pub indicators: ChildNodes<LocationGroup>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum LocationMessage {
    LocationRenewed,
    Indicator(KeyedChildEvent<LocationIndicatorKey, Infallible>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<LocationIndicatorKey, Infallible>> for LocationMessage {
    fn from(event: KeyedChildEvent<LocationIndicatorKey, Infallible>) -> Self {
        LocationMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for LocationMessage {
    fn from(message: NodeStateMessage) -> Self {
        LocationMessage::State(message)
    }
}

impl Index<LocationIndicatorKey> for LocationGroup {
    type Output = dyn IndicatorNode<LocationGroup>;

    fn index(&self, key: LocationIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for LocationGroup {
    type ChildKey = LocationIndicatorKey;
    type Child = dyn IndicatorNode<LocationGroup>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent LatestSourceValue<LocationUpdateSource>;
    type Message = LocationMessage;

    fn child_keys(&self) -> impl Iterator<Item = LocationIndicatorKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for LocationGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Location.title())
    }
}

impl Default for LocationGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::Location));
        Self {
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    LocationIndicatorKey::LocationSource,
                    LocationSource::default(),
                )
                .quiet(&state, LocationIndicatorKey::Place, PlaceFix::default())
                .quiet(
                    &state,
                    LocationIndicatorKey::Estimate,
                    EstimateAccuracy::default(),
                )
                .quiet(
                    &state,
                    LocationIndicatorKey::Radio,
                    RadioEstimate::default(),
                )
                .quiet(
                    &state,
                    LocationIndicatorKey::Updates,
                    LocationUpdates::default(),
                ),
            state,
        }
    }
}

impl LocationGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        location: &'node LatestSourceValue<LocationUpdateSource>,
    ) -> Vec<MenuItem<'node, LocationMessage>> {
        self.indicators
            .menu_rows(location, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        location: &'node LatestSourceValue<LocationUpdateSource>,
    ) -> Element<'node, LocationMessage> {
        let icon = LOCATION_GLYPH.view(config.theme.font.icon_size_px, text_color);
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon,
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            location,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        clock: Clock,
        location: &LatestSourceValue<LocationUpdateSource>,
    ) -> CardOffer {
        self.indicators.named_card(row, location, config, clock)
    }

    pub fn update(
        &mut self,
        message: LocationMessage,
        config: &Config,
        clock: Clock,
        location: &LatestSourceValue<LocationUpdateSource>,
    ) -> NodeAction<LocationMessage> {
        match message {
            LocationMessage::LocationRenewed => {
                self.indicators
                    .all_readings_changed(location, &self.state, config, clock)
            }
            LocationMessage::Indicator(KeyedChildEvent { key, event }) => {
                self.indicators
                    .update(key, event, location, &self.state, config, clock)
            }
            LocationMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
