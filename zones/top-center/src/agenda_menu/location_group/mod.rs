use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, NodeAction, NodeGestures, NodeStateMessage,
    group_state_changed, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::location_indicators::LocationIndicatorKey,
    menu_handles::menu_group_keys::AgendaGroupKey,
};
use sottomano_system_readings::weather::situo_location_fix::LocationUpdateSource;
use sottomano_toml_config::Config;

use self::{
    estimate_accuracy::EstimateAccuracy, location_source::LocationSource,
    location_updates::LocationUpdates, place::PlaceFix, radio_estimate::RadioEstimate,
};
use crate::agenda_menu::{AgendaInput, AgendaMenu, menu_routing::AgendaMenuMessage};

mod estimate_accuracy;
mod location_source;
mod location_updates;
mod place;
mod radio_estimate;

pub struct LocationGroup {
    pub indicators: BTreeMap<LocationIndicatorKey, Box<dyn IndicatorNode<LocationGroup>>>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum LocationMessage {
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for LocationGroup {
    type ChildKey = LocationIndicatorKey;
    type Child = dyn IndicatorNode<LocationGroup>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent LatestSourceValue<LocationUpdateSource>;
    type Message = LocationMessage;

    fn child_keys(&self) -> impl Iterator<Item = LocationIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for LocationGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Location.title())
    }
}

impl Default for LocationGroup {
    fn default() -> Self {
        let state = GroupState::default();
        Self {
            indicators: {
                let indicators: [(LocationIndicatorKey, Box<dyn IndicatorNode<LocationGroup>>); 5] = [
                    (
                        LocationIndicatorKey::LocationSource,
                        Box::new(LocationSource::default()),
                    ),
                    (LocationIndicatorKey::Place, Box::new(PlaceFix::default())),
                    (
                        LocationIndicatorKey::Estimate,
                        Box::new(EstimateAccuracy::default()),
                    ),
                    (
                        LocationIndicatorKey::Radio,
                        Box::new(RadioEstimate::default()),
                    ),
                    (
                        LocationIndicatorKey::Updates,
                        Box::new(LocationUpdates::default()),
                    ),
                ];
                BTreeMap::from(indicators)
            },
            state,
        }
    }
}

impl GroupNode for LocationGroup {
    type Parent = AgendaMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(
        &'node self,
        input: AgendaInput<'node>,
    ) -> &'node LatestSourceValue<LocationUpdateSource> {
        input.location
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::MapPin(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        _input: AgendaInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let icon = self
            .node_glyph()
            .view(config.theme.font.icon_size_px, text_color);
        GroupHeadline {
            title: self.to_string(),
            icon,
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &AgendaGroupKey,
        message: LocationMessage,
        input: AgendaInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<LocationMessage> {
        let location = input.location;
        match message {
            LocationMessage::Indicator(KeyedChildEvent { key, event }) => Self::update_indicator(
                &mut self.indicators,
                KeyedChildEvent { key, event },
                location,
                group_key,
                &self.state,
                config,
                clock,
            ),
            LocationMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: AgendaInput<'_>,
        _config: &Config,
    ) -> Subscription<LocationMessage> {
        Subscription::none()
    }

    fn parent_reading_changed(
        &mut self,
        group_key: &AgendaGroupKey,
        input: AgendaInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<LocationMessage> {
        Self::readings_changed(
            &mut self.indicators,
            |_key| true,
            input.location,
            group_key,
            config,
            clock,
        )
    }
}

impl From<KeyedGroupMessage<AgendaGroupKey, LocationMessage>> for AgendaMenuMessage {
    fn from(keyed: KeyedGroupMessage<AgendaGroupKey, LocationMessage>) -> Self {
        AgendaMenuMessage::Location(keyed.message)
    }
}

impl TryFrom<AgendaMenuMessage> for LocationMessage {
    type Error = AgendaMenuMessage;

    fn try_from(message: AgendaMenuMessage) -> Result<Self, AgendaMenuMessage> {
        match message {
            AgendaMenuMessage::Location(message) => Ok(message),
            other => Err(other),
        }
    }
}
