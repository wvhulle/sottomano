use situo_client::{FixOrigin, LocationUpdate};
use sottomano_panel_nodes::group_indicators::node_tree::{CardedNode, NodeValue};
use sottomano_surfaces::hover_cards::hover_card_body::hover_card_source_delivery::HoverCard;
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
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        AlertDeclaration, BusLink, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, PanelItem, PanelNode, PinState, Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
};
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
    SnapshotFetch, SnapshotSource, system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{
    estimate_accuracy::EstimateAccuracy,
    location_source::LocationSource,
    location_updates::{LocationUpdates, update_status_look},
    place::PlaceFix,
    radio_estimate::RadioEstimate,
};

const LOCATION_GLYPH: IconGlyph = IconGlyph::Phosphor(Phosphor::MapPin(Weight::Regular));

pub struct LocationGroup {
    pub location: SubscribedSnapshot<LocationUpdate>,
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
    Location(SnapshotFetch<LocationUpdate>),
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
                state: row_state(LocationUpdate::NAME),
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
    fn row_input(&self) -> &'_ SubscribedSnapshot<LocationUpdate> {
        &self.location
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, LocationMessage>> {
        let input = self.row_input();
        [
            (self.presence_of_location_source() == Presence::Listed).then(|| {
                self.location_source.state.menu_item(
                    self.location_source
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            input,
                            &self.state,
                        )
                        .map(LocationMessage::LocationSource),
                    &self.state,
                )
            }),
            (self.presence_of_place_fix() == Presence::Listed).then(|| {
                self.place_fix.state.menu_item(
                    self.place_fix
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            input,
                            &self.state,
                        )
                        .map(LocationMessage::PlaceFix),
                    &self.state,
                )
            }),
            (self.presence_of_estimate_accuracy() == Presence::Listed).then(|| {
                self.estimate_accuracy.state.menu_item(
                    self.estimate_accuracy
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            input,
                            &self.state,
                        )
                        .map(LocationMessage::EstimateAccuracy),
                    &self.state,
                )
            }),
            (self.presence_of_radio_estimate() == Presence::Listed).then(|| {
                self.radio_estimate.state.menu_item(
                    self.radio_estimate
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            input,
                            &self.state,
                        )
                        .map(LocationMessage::RadioEstimate),
                    &self.state,
                )
            }),
            (self.presence_of_location_updates() == Presence::Listed).then(|| {
                self.location_updates.state.menu_item(
                    self.location_updates
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            input,
                            &self.state,
                        )
                        .map(LocationMessage::LocationUpdates),
                    &self.state,
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<LocationMessage> {
        NodeAction::Batch(vec![
            self.location_source
                .update(message.clone(), config, clock, &self.state)
                .map(LocationMessage::LocationSource),
            self.place_fix
                .update(message.clone(), config, clock, &self.state)
                .map(LocationMessage::PlaceFix),
            self.estimate_accuracy
                .update(message.clone(), config, clock, &self.state)
                .map(LocationMessage::EstimateAccuracy),
            self.radio_estimate
                .update(message.clone(), config, clock, &self.state)
                .map(LocationMessage::RadioEstimate),
            self.location_updates
                .update(message.clone(), config, clock, &self.state)
                .map(LocationMessage::LocationUpdates),
        ])
    }

    #[must_use]
    pub fn presence_of_radio_estimate(&self) -> Presence {
        let location = &self.location;
        match NodeValue::from(location).unlisted_while_missing() {
            NodeValue::Fresh(fix) | NodeValue::Stale(fix) => match fix.fix.origin {
                FixOrigin::Estimated(_) => Presence::Listed,
                FixOrigin::Manual | FixOrigin::Pinned => Presence::Unlisted,
            },
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Valueless => Presence::Listed,
        }
    }

    #[must_use]
    pub fn presence_of_location_source(&self) -> Presence {
        let location = &self.location;
        match NodeValue::from(location) {
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Unlisted,
        }
    }

    #[must_use]
    pub fn presence_of_estimate_accuracy(&self) -> Presence {
        let location = &self.location;
        match NodeValue::from(location).unlisted_while_missing() {
            NodeValue::Fresh(fix) | NodeValue::Stale(fix) => match fix.fix.origin {
                FixOrigin::Estimated(_) => Presence::Listed,
                FixOrigin::Manual | FixOrigin::Pinned => Presence::Unlisted,
            },
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Valueless => Presence::Listed,
        }
    }

    #[must_use]
    pub fn presence_of_location_updates(&self) -> Presence {
        let location = &self.location;
        match NodeValue::from(location).unlisted_while_missing() {
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Listed,
        }
    }

    #[must_use]
    pub fn presence_of_place_fix(&self) -> Presence {
        let location = &self.location;
        match NodeValue::from(location).unlisted_while_missing() {
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Listed,
        }
    }
}

impl PanelNode for LocationGroup {
    type Message = LocationMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, LocationMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, LocationMessage> {
            LOCATION_GLYPH.view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::Handle(_) => icon_view(config),
            DrawPlacement::PanelItem => row((self.state.pin == PinState::Pinned)
                .then(|| PanelItem::new(icon_view(config)).group_view(&self.state, config))
                .into_iter()
                .chain(
                    [
                        (self.location_source.state.effective_pin(&self.state) == PinState::Pinned
                            && self.presence_of_location_source() == Presence::Listed)
                            .then(|| {
                                self.location_source
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        self.row_input(),
                                        &self.state,
                                    )
                                    .map(LocationMessage::LocationSource)
                            }),
                        (self.place_fix.state.effective_pin(&self.state) == PinState::Pinned
                            && self.presence_of_place_fix() == Presence::Listed)
                            .then(|| {
                                self.place_fix
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        self.row_input(),
                                        &self.state,
                                    )
                                    .map(LocationMessage::PlaceFix)
                            }),
                        (self.estimate_accuracy.state.effective_pin(&self.state)
                            == PinState::Pinned
                            && self.presence_of_estimate_accuracy() == Presence::Listed)
                            .then(|| {
                                self.estimate_accuracy
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        self.row_input(),
                                        &self.state,
                                    )
                                    .map(LocationMessage::EstimateAccuracy)
                            }),
                        (self.radio_estimate.state.effective_pin(&self.state) == PinState::Pinned
                            && self.presence_of_radio_estimate() == Presence::Listed)
                            .then(|| {
                                self.radio_estimate
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        self.row_input(),
                                        &self.state,
                                    )
                                    .map(LocationMessage::RadioEstimate)
                            }),
                        (self.location_updates.state.effective_pin(&self.state)
                            == PinState::Pinned
                            && self.presence_of_location_updates() == Presence::Listed)
                            .then(|| {
                                self.location_updates
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        self.row_input(),
                                        &self.state,
                                    )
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
        _parent_state: Self::ParentState<'_>,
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
                            &self.state,
                        )
                        .map(LocationMessage::LocationUpdates),
                    None => NodeAction::None,
                }
            }
            LocationMessage::LocationSource(message) => self
                .location_source
                .update(message, config, clock, &self.state)
                .map(LocationMessage::LocationSource),
            LocationMessage::PlaceFix(message) => self
                .place_fix
                .update(message, config, clock, &self.state)
                .map(LocationMessage::PlaceFix),
            LocationMessage::EstimateAccuracy(message) => self
                .estimate_accuracy
                .update(message, config, clock, &self.state)
                .map(LocationMessage::EstimateAccuracy),
            LocationMessage::RadioEstimate(message) => self
                .radio_estimate
                .update(message, config, clock, &self.state)
                .map(LocationMessage::RadioEstimate),
            LocationMessage::LocationUpdates(message) => self
                .location_updates
                .update(message, config, clock, &self.state)
                .map(LocationMessage::LocationUpdates),
            LocationMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                self.system_bus.adopt(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            LocationMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<LocationMessage> {
        let readers_live = [
            self.location_source.state.liveness(&self.state),
            self.place_fix.state.liveness(&self.state),
            self.estimate_accuracy.state.liveness(&self.state),
            self.radio_estimate.state.liveness(&self.state),
            self.location_updates.state.liveness(&self.state),
        ]
        .iter()
        .any(|liveness| *liveness != Liveness::Closed);
        if readers_live {
            self.system_bus
                .snapshot_subscription::<LocationUpdate>(|bus| bus)
                .map(LocationMessage::Location)
        } else {
            Subscription::none()
        }
    }
}

impl LocationGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Location.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        match row {
            name if *name == self.location_source.name() => {
                Some(
                    self.location_source
                        .hover_card(config, clock, self.row_input(), &self.state),
                )
            }
            name if *name == self.place_fix.name() => {
                Some(
                    self.place_fix
                        .hover_card(config, clock, self.row_input(), &self.state),
                )
            }
            name if *name == self.estimate_accuracy.name() => Some(
                self.estimate_accuracy
                    .hover_card(config, clock, self.row_input(), &self.state),
            ),
            name if *name == self.radio_estimate.name() => {
                Some(
                    self.radio_estimate
                        .hover_card(config, clock, self.row_input(), &self.state),
                )
            }
            name if *name == self.location_updates.name() => Some(
                self.location_updates
                    .hover_card(config, clock, self.row_input(), &self.state),
            ),
            _ => None,
        }
    }
}
