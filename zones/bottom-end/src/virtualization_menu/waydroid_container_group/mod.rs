use std::sync::Arc;

use sottomano_panel_nodes::group_indicators::node_tree::{BusLink, CardedNode};
use sottomano_surfaces::{
    background_runtime::background_work::{polled_subscription, pushed_subscription},
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
};
use sottomano_system_readings::{
    Source,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
    waydroid_container::{WaydroidListingSource, WaydroidProbeSource, WaydroidReadoutSource},
};
mod waydroid_rows;
mod waydroid_session_row;

use corredo::popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, Space},
};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage,
        PanelItem, PanelNode, PinState,
    },
    unit_switch::UnitSwitch,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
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

pub const WAYDROID_CONTAINER_UNIT: &str = "waydroid-container.service";

#[derive(Clone, Copy)]
pub struct WaydroidRowFromParent<'parent> {
    pub probe: &'parent LatestSourceValue<WaydroidProbeSource>,
    pub listing: &'parent LatestSourceValue<WaydroidListingSource>,
    pub detail: &'parent LatestSourceValue<WaydroidReadoutSource>,
}

impl WaydroidRowFromParent<'_> {
    fn shown_state(&self) -> Option<&WaydroidState> {
        match self.detail.get() {
            Some(readout) => Some(&readout.state),
            None => self.listing.get().map(|listing| &listing.state),
        }
    }
}

pub struct WaydroidContainerGroup {
    pub probe: LatestSourceValue<WaydroidProbeSource>,
    pub listing: LatestSourceValue<WaydroidListingSource>,
    pub detail: LatestSourceValue<WaydroidReadoutSource>,
    pub container: WaydroidContainerRow,
    pub session: WaydroidSessionRow,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum WaydroidGroupMessage {
    Probe(Result<Arc<WaydroidProbe>, <WaydroidProbeSource as Source>::SourceError>),
    Listing(Result<Arc<WaydroidListing>, <WaydroidListingSource as Source>::SourceError>),
    Readout(Result<Arc<WaydroidReadout>, <WaydroidReadoutSource as Source>::SourceError>),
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
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            system_bus: BusLink::Connecting,
            probe: LatestSourceValue::default(),
            listing: LatestSourceValue::default(),
            detail: LatestSourceValue::default(),
            container: WaydroidContainerRow {
                container_switch: UnitSwitch::new(
                    ScopedSystemdUnit {
                        scope: SystemdUnitScope::SystemWide,
                        unit_name: WAYDROID_CONTAINER_UNIT.to_owned(),
                    },
                    CONTAINER_SWITCH_FACE,
                    BusLink::Connecting,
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
    pub(super) fn row_input(&self) -> WaydroidRowFromParent<'_> {
        WaydroidRowFromParent {
            probe: &self.probe,
            listing: &self.listing,
            detail: &self.detail,
        }
    }

    fn status_look(&self) -> StatusLook {
        match self.probe.get() {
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

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, WaydroidGroupMessage>> {
        let place = DrawPlacement::MenuRow(layout);
        let container = self.container.state.menu_item(
            self.container
                .view(config, clock, place, self.row_input(), &self.state)
                .map(WaydroidGroupMessage::Container),
            &self.state,
        );
        match self.row_input().shown_state() {
            Some(state) if state.container_run_state() == ContainerRunState::Running => vec![
                container,
                self.session.state.menu_item(
                    self.session
                        .view(config, clock, place, self.row_input(), &self.state)
                        .map(WaydroidGroupMessage::Session),
                    &self.state,
                ),
            ],
            Some(_) | None => vec![container],
        }
    }

    fn forward_to_rows(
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
                    &self.state,
                )
                .map(WaydroidGroupMessage::Container),
            self.session
                .update(
                    WaydroidSessionMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(WaydroidGroupMessage::Session),
        ])
    }
}

impl PanelNode for WaydroidContainerGroup {
    type Message = WaydroidGroupMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, WaydroidGroupMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(glyph_looks(
                        android_glyph(),
                        self.status_look(),
                        config.theme.font.icon_size_px,
                    ))
                    .value(Space::new())
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let pinned_group: Vec<Element<'node, WaydroidGroupMessage>> = match self.state.pin {
                    PinState::Pinned => {
                        vec![PanelItem::new(self.icon_view(config)).group_view(&self.state, config)]
                    }
                    PinState::Unpinned => Vec::new(),
                };
                let input = self.row_input();
                let pinned_container = match self.container.state.effective_pin(&self.state) {
                    PinState::Pinned => vec![
                        self.container
                            .view(config, clock, DrawPlacement::PanelItem, input, &self.state)
                            .map(WaydroidGroupMessage::Container),
                    ],
                    PinState::Unpinned => Vec::new(),
                };
                let pinned_session = match self.session.state.effective_pin(&self.state) {
                    PinState::Pinned => vec![
                        self.session
                            .view(config, clock, DrawPlacement::PanelItem, input, &self.state)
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
            DrawPlacement::Handle(_) => self.icon_view(config),
        }
    }

    fn update(
        &mut self,
        message: WaydroidGroupMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<WaydroidGroupMessage> {
        match message {
            WaydroidGroupMessage::Probe(delivery) => {
                self.probe.receive_pushed(delivery);
                NodeAction::None
            }
            WaydroidGroupMessage::Listing(delivery) => {
                self.listing.receive_polled(delivery, clock);
                NodeAction::None
            }
            WaydroidGroupMessage::Readout(delivery) => {
                self.detail.receive_polled(delivery, clock);
                NodeAction::None
            }
            WaydroidGroupMessage::Container(message) => self
                .container
                .update(message, config, clock, &self.state)
                .map(WaydroidGroupMessage::Container),
            WaydroidGroupMessage::Session(message) => self
                .session
                .update(message, config, clock, &self.state)
                .map(WaydroidGroupMessage::Session),
            WaydroidGroupMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.system_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            WaydroidGroupMessage::State(message) => {
                self.system_bus.adopt(&message);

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
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<WaydroidGroupMessage> {
        let rows_liveness = [
            self.state.liveness(),
            self.container.state.liveness(&self.state),
            self.session.state.liveness(&self.state),
        ];
        let listed = rows_liveness
            .iter()
            .any(|liveness| *liveness != Liveness::Closed);
        let detailed = rows_liveness.contains(&Liveness::Open);
        Subscription::batch([
            pushed_subscription(WaydroidProbeSource).map(WaydroidGroupMessage::Probe),
            if listed {
                self.system_bus
                    .subscription(|system_bus| {
                        polled_subscription(WaydroidListingSource { system_bus })
                    })
                    .map(WaydroidGroupMessage::Listing)
            } else {
                Subscription::none()
            },
            if detailed {
                self.system_bus
                    .subscription(|system_bus| {
                        polled_subscription(WaydroidReadoutSource { system_bus })
                    })
                    .map(WaydroidGroupMessage::Readout)
            } else {
                Subscription::none()
            },
            self.container
                .subscription(config, &self.state)
                .map(WaydroidGroupMessage::Container),
        ])
    }
}

impl WaydroidContainerGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::WaydroidContainer.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        match row {
            name if *name == self.container.name() => {
                Some(
                    self.container
                        .hover_card(config, clock, self.row_input(), &self.state),
                )
            }
            name if *name == self.session.name() => {
                Some(
                    self.session
                        .hover_card(config, clock, self.row_input(), &self.state),
                )
            }
            _ => None,
        }
    }
}
