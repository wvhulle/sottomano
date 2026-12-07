mod estimate_accuracy;
mod location_source;
mod location_updates;
mod place;
mod radio_estimate;

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{Alignment, Element, Subscription, widget::row};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotDelivery, SnapshotSource, system_protocol_clients::dbus_desktop_buses::SystemBus,
    weather::situo_location_fix::Location,
};
use sottomano_toml_config::Config;

use self::{
    estimate_accuracy::EstimateAccuracy,
    location_source::LocationSource,
    location_updates::{LocationUpdates, update_status_look},
    place::PlaceFix,
    radio_estimate::RadioEstimate,
};
use crate::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        AlertDeclaration, BusLink, GroupState, IndicatorState, Liveness, NodeAction, NodeCard,
        NodeFeed, NodePlace, NodeStateMessage, PanelItem, PanelNode, PinState, Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

const LOCATION_GLYPH: IconGlyph = IconGlyph::Phosphor(Phosphor::MapPin(Weight::Regular));

#[derive(Clone, Copy)]
pub struct LocationRowInput<'input> {
    pub location: &'input SubscribedSnapshot<Location>,
    pub place: NodePlace,
}

pub struct LocationGroup {
    pub location: SubscribedSnapshot<Location>,
    pub location_source: LocationSource,
    pub place_fix: PlaceFix,
    pub estimate_accuracy: EstimateAccuracy,
    pub radio_estimate: RadioEstimate,
    pub location_updates: LocationUpdates,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum LocationMessage {
    Location(SnapshotDelivery<Location>),
    LocationSource(NodeStateMessage),
    PlaceFix(NodeStateMessage),
    EstimateAccuracy(NodeStateMessage),
    RadioEstimate(NodeStateMessage),
    LocationUpdates(NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for LocationMessage {
    fn from(message: NodeStateMessage) -> Self {
        LocationMessage::State(message)
    }
}

impl Default for LocationGroup {
    fn default() -> Self {
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Location))
        };
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
        Self {
            system_bus: BusLink::Disconnected,
            location: SubscribedSnapshot::default(),
            location_source: LocationSource {
                state: row_state(Location::NAME),
            },
            place_fix: PlaceFix {
                state: row_state("Place"),
            },
            estimate_accuracy: EstimateAccuracy {
                state: row_state("Estimate"),
            },
            radio_estimate: RadioEstimate {
                state: row_state("Radio"),
            },
            location_updates: LocationUpdates {
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    ..row_state("Updates")
                },
            },
            state,
        }
    }
}

impl LocationGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Location.title())
    }

    fn row_input(&self, place: NodePlace) -> LocationRowInput<'_> {
        LocationRowInput {
            location: &self.location,
            place,
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, LocationMessage> {
        LOCATION_GLYPH.view(config.theme.font.icon_size_px, text_color)
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, LocationMessage>> {
        let input = self.row_input(NodePlace::MenuRow(layout));
        let location = &self.location;
        [
            (self.location_source.presence(location) == Presence::Listed).then(|| {
                self.location_source.state.menu_item(
                    self.location_source
                        .view(config, clock, input)
                        .map(LocationMessage::LocationSource),
                )
            }),
            (self.place_fix.presence(location) == Presence::Listed).then(|| {
                self.place_fix.state.menu_item(
                    self.place_fix
                        .view(config, clock, input)
                        .map(LocationMessage::PlaceFix),
                )
            }),
            (self.estimate_accuracy.presence(location) == Presence::Listed).then(|| {
                self.estimate_accuracy.state.menu_item(
                    self.estimate_accuracy
                        .view(config, clock, input)
                        .map(LocationMessage::EstimateAccuracy),
                )
            }),
            (self.radio_estimate.presence(location) == Presence::Listed).then(|| {
                self.radio_estimate.state.menu_item(
                    self.radio_estimate
                        .view(config, clock, input)
                        .map(LocationMessage::RadioEstimate),
                )
            }),
            (self.location_updates.presence(location) == Presence::Listed).then(|| {
                self.location_updates.state.menu_item(
                    self.location_updates
                        .view(config, clock, input)
                        .map(LocationMessage::LocationUpdates),
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config) -> NodeCard {
        let location = &self.location;
        match row {
            name if *name == self.location_source.name() => NodeCard::described(
                self.location_source.sections(location),
                &self
                    .location_source
                    .gestures(config, self.row_input(NodePlace::PanelItem)),
            ),
            name if *name == self.place_fix.name() => NodeCard::described(
                self.place_fix.sections(location),
                &self
                    .place_fix
                    .gestures(config, self.row_input(NodePlace::PanelItem)),
            ),
            name if *name == self.estimate_accuracy.name() => NodeCard::described(
                self.estimate_accuracy.sections(location),
                &self
                    .estimate_accuracy
                    .gestures(config, self.row_input(NodePlace::PanelItem)),
            ),
            name if *name == self.radio_estimate.name() => NodeCard::described(
                self.radio_estimate.sections(location),
                &self
                    .radio_estimate
                    .gestures(config, self.row_input(NodePlace::PanelItem)),
            ),
            name if *name == self.location_updates.name() => NodeCard::described(
                self.location_updates.sections(location),
                &self
                    .location_updates
                    .gestures(config, self.row_input(NodePlace::PanelItem)),
            ),
            _ => NodeCard::default(),
        }
    }

    fn to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<LocationMessage> {
        NodeAction::Batch(vec![
            self.location_source
                .update(message.clone(), config, clock)
                .map(LocationMessage::LocationSource),
            self.place_fix
                .update(message.clone(), config, clock)
                .map(LocationMessage::PlaceFix),
            self.estimate_accuracy
                .update(message.clone(), config, clock)
                .map(LocationMessage::EstimateAccuracy),
            self.radio_estimate
                .update(message.clone(), config, clock)
                .map(LocationMessage::RadioEstimate),
            self.location_updates
                .update(message.clone(), config, clock)
                .map(LocationMessage::LocationUpdates),
        ])
    }
}

impl PanelNode for LocationGroup {
    type Message = LocationMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, LocationMessage> {
        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::Handle(_) => self.icon_view(config),
            NodePlace::PanelItem => row((self.state.pin == PinState::Pinned)
                .then(|| PanelItem::new(self.icon_view(config)).group_view(&self.state, config))
                .into_iter()
                .chain(
                    [
                        (self.location_source.state.effective_pin() == PinState::Pinned
                            && self.location_source.presence(&self.location) == Presence::Listed)
                            .then(|| {
                                self.location_source
                                    .view(config, clock, self.row_input(NodePlace::PanelItem))
                                    .map(LocationMessage::LocationSource)
                            }),
                        (self.place_fix.state.effective_pin() == PinState::Pinned
                            && self.place_fix.presence(&self.location) == Presence::Listed)
                            .then(|| {
                                self.place_fix
                                    .view(config, clock, self.row_input(NodePlace::PanelItem))
                                    .map(LocationMessage::PlaceFix)
                            }),
                        (self.estimate_accuracy.state.effective_pin() == PinState::Pinned
                            && self.estimate_accuracy.presence(&self.location) == Presence::Listed)
                            .then(|| {
                                self.estimate_accuracy
                                    .view(config, clock, self.row_input(NodePlace::PanelItem))
                                    .map(LocationMessage::EstimateAccuracy)
                            }),
                        (self.radio_estimate.state.effective_pin() == PinState::Pinned
                            && self.radio_estimate.presence(&self.location) == Presence::Listed)
                            .then(|| {
                                self.radio_estimate
                                    .view(config, clock, self.row_input(NodePlace::PanelItem))
                                    .map(LocationMessage::RadioEstimate)
                            }),
                        (self.location_updates.state.effective_pin() == PinState::Pinned
                            && self.location_updates.presence(&self.location) == Presence::Listed)
                            .then(|| {
                                self.location_updates
                                    .view(config, clock, self.row_input(NodePlace::PanelItem))
                                    .map(LocationMessage::LocationUpdates)
                            }),
                    ]
                    .into_iter()
                    .flatten(),
                ))
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: LocationMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<LocationMessage> {
        match message {
            LocationMessage::Location(delivery) => {
                self.location.receive(delivery, clock);
                match self.location.get() {
                    Some(fix) => self
                        .location_updates
                        .state
                        .raised(
                            NodeAlert::from(update_status_look(fix.update_status)),
                            &self.location_updates.name(),
                            config,
                            clock,
                        )
                        .map(LocationMessage::LocationUpdates),
                    None => NodeAction::None,
                }
            }
            LocationMessage::LocationSource(message) => self
                .location_source
                .update(message, config, clock)
                .map(LocationMessage::LocationSource),
            LocationMessage::PlaceFix(message) => self
                .place_fix
                .update(message, config, clock)
                .map(LocationMessage::PlaceFix),
            LocationMessage::EstimateAccuracy(message) => self
                .estimate_accuracy
                .update(message, config, clock)
                .map(LocationMessage::EstimateAccuracy),
            LocationMessage::RadioEstimate(message) => self
                .radio_estimate
                .update(message, config, clock)
                .map(LocationMessage::RadioEstimate),
            LocationMessage::LocationUpdates(message) => self
                .location_updates
                .update(message, config, clock)
                .map(LocationMessage::LocationUpdates),
            LocationMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                self.system_bus.adopt(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![restored, self.to_rows(&message, config, clock)])
            }
            LocationMessage::State(message) => {
                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.to_rows(&inherit, config, clock)])
            }
        }
    }

    fn subscription(&self, _config: &Config) -> Subscription<LocationMessage> {
        let readers_live = [
            self.location_source.state.liveness(),
            self.place_fix.state.liveness(),
            self.estimate_accuracy.state.liveness(),
            self.radio_estimate.state.liveness(),
            self.location_updates.state.liveness(),
        ]
        .iter()
        .any(|liveness| *liveness != Liveness::Closed);
        if readers_live {
            NodeFeed::on_bus::<Location, _>(
                &self.system_bus,
                |bus, ()| bus,
                LocationMessage::Location,
            )
            .subscription()
        } else {
            Subscription::none()
        }
    }
}
