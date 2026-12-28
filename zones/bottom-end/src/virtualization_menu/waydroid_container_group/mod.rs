mod android_container;
mod android_session;
use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState,
        HeadlineValue, IndicatorNode, KeyedChildEvent, Liveness, NodeAction, NodeGestures,
        NodeStateMessage, panel_node::PanelNode,
    },
    toggle_control::SwitchPosition,
    unit_switch::{UnitSwitch, UnitSwitchMessage},
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::waydroid_indicators::WaydroidKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_commands::sink_write_errors::GuestPowerError;
use sottomano_system_readings::{
    Source,
    backing_service_availability::Availability,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
    systemd_units_journal::{ScopedSystemdUnit, SystemdUnitScope},
    waydroid_container::{
        WaydroidListing, WaydroidListingSource, WaydroidProbe, WaydroidProbeSource,
        WaydroidReadout, WaydroidReadoutSource, WaydroidState,
    },
};
use sottomano_toml_config::Config;

use self::{
    android_container::{AndroidContainer, CONTAINER_SWITCH_FACE},
    android_session::AndroidSession,
};

pub const WAYDROID_CONTAINER_UNIT: &str = "waydroid-container.service";

pub struct WaydroidReadings {
    pub probe: LatestSourceValue<WaydroidProbeSource>,
    pub listing: LatestSourceValue<WaydroidListingSource>,
    pub detail: LatestSourceValue<WaydroidReadoutSource>,
    pub container_switch: UnitSwitch,
}

impl WaydroidReadings {
    fn shown_state(&self) -> Option<&WaydroidState> {
        match self.detail.get() {
            Some(readout) => Some(&readout.state),
            None => self.listing.get().map(|listing| &listing.state),
        }
    }
}

pub struct WaydroidContainerGroup {
    pub readings: WaydroidReadings,
    pub system_bus: BusLink<SystemBus>,
    pub indicators: ChildNodes<WaydroidContainerGroup>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum WaydroidIndicatorMessage {
    ContainerPressed,
    SessionPressed(SwitchPosition),
    SessionRefused(GuestPowerError),
}

#[derive(Debug, Clone)]
pub enum WaydroidGroupMessage {
    Probe(Result<WaydroidProbe, <WaydroidProbeSource as Source>::SourceError>),
    Listing(Result<WaydroidListing, <WaydroidListingSource as Source>::SourceError>),
    Readout(Result<WaydroidReadout, <WaydroidReadoutSource as Source>::SourceError>),
    ContainerSwitch(UnitSwitchMessage),
    Indicator(KeyedChildEvent<WaydroidKey, WaydroidIndicatorMessage>),
    State(NodeStateMessage),
}

impl Default for WaydroidContainerGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(
            IndicatorGroupFamily::WaydroidContainer,
        ));
        Self {
            readings: WaydroidReadings {
                probe: LatestSourceValue::default(),
                listing: LatestSourceValue::default(),
                detail: LatestSourceValue::default(),
                container_switch: UnitSwitch::new(
                    ScopedSystemdUnit {
                        scope: SystemdUnitScope::SystemWide,
                        unit_name: WAYDROID_CONTAINER_UNIT.to_owned(),
                    },
                    CONTAINER_SWITCH_FACE,
                    BusLink::Connecting,
                ),
            },
            system_bus: BusLink::Connecting,
            indicators: ChildNodes::default()
                .quiet(&state, WaydroidKey::Container, AndroidContainer::default())
                .quiet(&state, WaydroidKey::Session, AndroidSession::default()),
            state,
        }
    }
}

impl From<KeyedChildEvent<WaydroidKey, WaydroidIndicatorMessage>> for WaydroidGroupMessage {
    fn from(event: KeyedChildEvent<WaydroidKey, WaydroidIndicatorMessage>) -> Self {
        WaydroidGroupMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for WaydroidGroupMessage {
    fn from(message: NodeStateMessage) -> Self {
        WaydroidGroupMessage::State(message)
    }
}

impl Index<WaydroidKey> for WaydroidContainerGroup {
    type Output = dyn IndicatorNode<WaydroidContainerGroup>;

    fn index(&self, key: WaydroidKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for WaydroidContainerGroup {
    type ChildKey = WaydroidKey;
    type Child = dyn IndicatorNode<WaydroidContainerGroup>;
    type ChildMessage = WaydroidIndicatorMessage;
    type ChildInput<'parent> = &'parent WaydroidReadings;
    type Message = WaydroidGroupMessage;

    fn child_keys(&self) -> impl Iterator<Item = WaydroidKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for WaydroidContainerGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::WaydroidContainer.title())
    }
}

impl WaydroidContainerGroup {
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
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, WaydroidGroupMessage>> {
        self.indicators
            .menu_rows(&self.readings, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, WaydroidGroupMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: status_glyph(
                    IconGlyph::SimpleIcon(SimpleIcon::Android),
                    self.status_look(),
                    config.theme.font.icon_size_px,
                ),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            &self.readings,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators
            .named_card(row, &self.readings, config, clock)
    }

    pub fn update(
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
            WaydroidGroupMessage::ContainerSwitch(message) => self
                .readings
                .container_switch
                .update(message, clock)
                .map(WaydroidGroupMessage::ContainerSwitch)
                .into(),
            WaydroidGroupMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(WaydroidIndicatorMessage::ContainerPressed),
                ..
            }) => self
                .readings
                .container_switch
                .press()
                .map(WaydroidGroupMessage::ContainerSwitch)
                .into(),
            WaydroidGroupMessage::Indicator(KeyedChildEvent { key, event }) => self
                .indicators
                .update(key, event, &self.readings, &self.state, config, clock),
            WaydroidGroupMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.readings.container_switch.adopt_buses(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<WaydroidGroupMessage> {
        let liveness = self.indicators.widest_liveness(&self.state);
        let listing = match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(WaydroidListingSource { system_bus })
                })
                .map(WaydroidGroupMessage::Listing),
        };
        let detail = match liveness {
            Liveness::Shown | Liveness::Closed => Subscription::none(),
            Liveness::Open => self
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(WaydroidReadoutSource { system_bus })
                })
                .map(WaydroidGroupMessage::Readout),
        };
        let container_switch = match self
            .indicators
            .liveness(WaydroidKey::Container, &self.state)
        {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .readings
                .container_switch
                .subscription()
                .map(WaydroidGroupMessage::ContainerSwitch),
        };
        Subscription::batch([
            source_subscription(WaydroidProbeSource).map(WaydroidGroupMessage::Probe),
            listing,
            detail,
            container_switch,
        ])
    }
}
