use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::SystemBus;

use crate::group_indicators::node_tree::BusLink;
mod waydroid_rows;
mod waydroid_session_row;

use corredo::popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, Space},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    SnapshotDelivery,
    backing_service_availability::Availability,
    container_run_state::ContainerRunState,
    systemd_units_journal::{ScopedSystemdUnit, SystemdUnitScope},
    waydroid_container::{WaydroidListing, WaydroidProbe, WaydroidReadout, WaydroidState},
};
use sottomano_toml_config::Config;

use self::{
    waydroid_rows::{
        CONTAINER_ROW_NAME, CONTAINER_SWITCH_FACE, SESSION_ROW_NAME, WaydroidContainerMessage,
        WaydroidContainerRow,
    },
    waydroid_session_row::{WaydroidSessionMessage, WaydroidSessionRow},
};
use crate::group_indicators::{
    node_tree::{
        GroupState, IndicatorState, Liveness, NodeAction, NodeCard, NodeFeed, NodePlace,
        NodeStateMessage, PanelItem, PanelNode, PinState,
    },
    subscribed_snapshot::SubscribedSnapshot,
    unit_switch::UnitSwitch,
};

const WAYDROID_CONTAINER_UNIT: &str = "waydroid-container.service";

#[derive(Default)]
pub struct WaydroidReadings {
    pub probe: SubscribedSnapshot<WaydroidProbe>,
    pub listing: SubscribedSnapshot<WaydroidListing>,
    pub detail: SubscribedSnapshot<WaydroidReadout>,
}

impl WaydroidReadings {
    fn shown_state(&self) -> Option<&WaydroidState> {
        match self.detail.get() {
            Some(readout) => Some(&readout.state),
            None => self.listing.get().map(|listing| &listing.state),
        }
    }
}

#[derive(Clone, Copy)]
pub struct WaydroidRowInput<'input> {
    pub readings: &'input WaydroidReadings,
    pub place: NodePlace,
}

pub struct WaydroidContainerGroup {
    pub readings: WaydroidReadings,
    pub container: WaydroidContainerRow,
    pub session: WaydroidSessionRow,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum WaydroidGroupMessage {
    Probe(SnapshotDelivery<WaydroidProbe>),
    Listing(SnapshotDelivery<WaydroidListing>),
    Readout(SnapshotDelivery<WaydroidReadout>),
    Container(WaydroidContainerMessage),
    Session(WaydroidSessionMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for WaydroidGroupMessage {
    fn from(message: NodeStateMessage) -> Self {
        WaydroidGroupMessage::State(message)
    }
}

fn android_glyph() -> IconGlyph {
    IconGlyph::SimpleIcon(SimpleIcon::Android)
}

impl Default for WaydroidContainerGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::WaydroidContainer,
        ));
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
        Self {
            system_bus: BusLink::Disconnected,
            readings: WaydroidReadings::default(),
            container: WaydroidContainerRow {
                container_switch: UnitSwitch::new(
                    ScopedSystemdUnit {
                        scope: SystemdUnitScope::SystemWide,
                        unit_name: WAYDROID_CONTAINER_UNIT.to_owned(),
                    },
                    CONTAINER_SWITCH_FACE,
                    BusLink::Disconnected,
                ),
                state: row_state(CONTAINER_ROW_NAME),
            },
            session: WaydroidSessionRow {
                state: row_state(SESSION_ROW_NAME),
            },
            state,
        }
    }
}

impl WaydroidContainerGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::WaydroidContainer.title())
    }

    fn status_look(&self) -> StatusLook {
        match self.readings.probe.get() {
            Some(probe) if probe.container_availability == Availability::Available => {
                StatusLook::default()
            }
            Some(_) | None => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }

    #[must_use]
    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, WaydroidGroupMessage> {
        status_glyph(
            android_glyph(),
            self.status_look(),
            config.theme.font.icon_size_px,
        )
    }

    fn row_input(&self, place: NodePlace) -> WaydroidRowInput<'_> {
        WaydroidRowInput {
            readings: &self.readings,
            place,
        }
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, WaydroidGroupMessage>> {
        let place = NodePlace::MenuRow(layout);
        let container = self.container.state.menu_item(
            self.container
                .view(config, clock, self.row_input(place))
                .map(WaydroidGroupMessage::Container),
        );
        match self.readings.shown_state() {
            Some(state) if state.container_run_state() == ContainerRunState::Running => vec![
                container,
                self.session.state.menu_item(
                    self.session
                        .view(config, clock, self.row_input(place))
                        .map(WaydroidGroupMessage::Session),
                ),
            ],
            Some(_) | None => vec![container],
        }
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config) -> NodeCard {
        match row {
            name if *name == self.container.name() => NodeCard::described(
                self.container.sections(&self.readings),
                &self
                    .container
                    .gestures(config, self.row_input(NodePlace::PanelItem)),
            ),
            name if *name == self.session.name() => NodeCard::described(
                self.session.sections(&self.readings),
                &self
                    .session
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
    ) -> NodeAction<WaydroidGroupMessage> {
        NodeAction::Batch(vec![
            self.container
                .update(
                    WaydroidContainerMessage::State(message.clone()),
                    config,
                    clock,
                )
                .map(WaydroidGroupMessage::Container),
            self.session
                .update(
                    WaydroidSessionMessage::State(message.clone()),
                    config,
                    clock,
                )
                .map(WaydroidGroupMessage::Session),
        ])
    }
}

impl PanelNode for WaydroidContainerGroup {
    type Message = WaydroidGroupMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, WaydroidGroupMessage> {
        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(glyph_looks(
                        android_glyph(),
                        self.status_look(),
                        config.theme.font.icon_size_px,
                    ))
                    .value(Space::new())
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => {
                let pinned_group: Vec<Element<'node, WaydroidGroupMessage>> = match self.state.pin {
                    PinState::Pinned => {
                        vec![PanelItem::new(self.icon_view(config)).group_view(&self.state, config)]
                    }
                    PinState::Unpinned => Vec::new(),
                };
                let input = self.row_input(NodePlace::PanelItem);
                let pinned_container = match self.container.state.effective_pin() {
                    PinState::Pinned => vec![
                        self.container
                            .view(config, clock, input)
                            .map(WaydroidGroupMessage::Container),
                    ],
                    PinState::Unpinned => Vec::new(),
                };
                let pinned_session = match self.session.state.effective_pin() {
                    PinState::Pinned => vec![
                        self.session
                            .view(config, clock, input)
                            .map(WaydroidGroupMessage::Session),
                    ],
                    PinState::Unpinned => Vec::new(),
                };
                Row::with_children(
                    pinned_group
                        .into_iter()
                        .chain(pinned_container)
                        .chain(pinned_session),
                )
                .align_y(Alignment::Center)
                .into()
            }
            NodePlace::Handle(_) => self.icon_view(config),
        }
    }

    fn update(
        &mut self,
        message: WaydroidGroupMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<WaydroidGroupMessage> {
        match message {
            WaydroidGroupMessage::Probe(delivery) => {
                self.readings.probe.receive(delivery, clock);
                NodeAction::None
            }
            WaydroidGroupMessage::Listing(delivery) => {
                self.readings.listing.receive(delivery, clock);
                NodeAction::None
            }
            WaydroidGroupMessage::Readout(delivery) => {
                self.readings.detail.receive(delivery, clock);
                NodeAction::None
            }
            WaydroidGroupMessage::Container(message) => self
                .container
                .update(message, config, clock)
                .map(WaydroidGroupMessage::Container),
            WaydroidGroupMessage::Session(message) => self
                .session
                .update(message, config, clock)
                .map(WaydroidGroupMessage::Session),
            WaydroidGroupMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                self.system_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![restored, self.to_rows(&message, config, clock)])
            }
            WaydroidGroupMessage::State(message) => {
                self.system_bus.adopt(&message);

                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.to_rows(&inherit, config, clock)])
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<WaydroidGroupMessage> {
        let rows_liveness = [
            self.state.liveness(),
            self.container.state.liveness(),
            self.session.state.liveness(),
        ];
        let listed = rows_liveness
            .iter()
            .any(|liveness| *liveness != Liveness::Closed);
        let detailed = rows_liveness.contains(&Liveness::Open);
        Subscription::batch([
            NodeFeed::snapshot_feed::<WaydroidProbe>((), WaydroidGroupMessage::Probe)
                .subscription(),
            if listed {
                NodeFeed::on_bus::<WaydroidListing, _>(
                    &self.system_bus,
                    |bus, ()| bus,
                    WaydroidGroupMessage::Listing,
                )
                .subscription()
            } else {
                Subscription::none()
            },
            if detailed {
                NodeFeed::on_bus::<WaydroidReadout, _>(
                    &self.system_bus,
                    |bus, ()| bus,
                    WaydroidGroupMessage::Readout,
                )
                .subscription()
            } else {
                Subscription::none()
            },
            self.container
                .subscription(config)
                .map(WaydroidGroupMessage::Container),
        ])
    }
}
