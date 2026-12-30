use std::collections::BTreeMap;

use sottomano_panel_nodes::group_indicators::node_tree::{
    GroupNode, KeyedGroupMessage, group_state_changed,
};
use sottomano_surfaces::{
    glyph_icons::icon_glyph::IconGlyph, menu_handles::menu_group_keys::VirtualizationGroupKey,
    shell_theme::engaged_looks::status_glyph,
};

use crate::virtualization_menu::{VirtualizationMenu, menu_routing::VirtualizationMenuMessage};
mod android_container;
mod android_session;
use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use iced::Subscription;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, ChildEvent, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage,
        panel_node::PanelNode,
    },
    toggle_control::SwitchPosition,
    unit_switch::{UnitSwitch, UnitSwitchMessage},
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::simple_icons::SimpleIcon,
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::waydroid_indicators::WaydroidKey,
    shell_theme::status_look::{Activity, StatusLook},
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
    pub indicators: BTreeMap<WaydroidKey, Box<dyn IndicatorNode<WaydroidContainerGroup>>>,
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
        let state = GroupState::default();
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
            indicators: {
                let indicators: [(WaydroidKey, Box<dyn IndicatorNode<WaydroidContainerGroup>>); 2] = [
                    (
                        WaydroidKey::Container,
                        Box::new(AndroidContainer::default()),
                    ),
                    (WaydroidKey::Session, Box::new(AndroidSession::default())),
                ];
                BTreeMap::from(indicators)
            },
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for WaydroidContainerGroup {
    type ChildKey = WaydroidKey;
    type Child = dyn IndicatorNode<WaydroidContainerGroup>;
    type ChildMessage = WaydroidIndicatorMessage;
    type ChildInput<'parent> = &'parent WaydroidReadings;
    type Message = WaydroidGroupMessage;

    fn child_keys(&self) -> impl Iterator<Item = WaydroidKey> {
        self.indicators.keys().copied()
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
}

impl GroupNode for WaydroidContainerGroup {
    type Parent = VirtualizationMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input(&self, (): ()) -> &WaydroidReadings {
        &self.readings
    }

    fn node_glyph(&self) -> IconGlyph {
        SimpleIcon::Android.into()
    }

    fn headline<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: status_glyph(
                self.node_glyph(),
                self.status_look(),
                config.theme.font.icon_size_px,
            ),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &VirtualizationGroupKey,
        message: WaydroidGroupMessage,
        _input: (),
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
            WaydroidGroupMessage::Indicator(KeyedChildEvent { key, event }) => {
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    &self.readings,
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            WaydroidGroupMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.readings.container_switch.adopt_buses(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(&self, _input: (), _config: &Config) -> Subscription<WaydroidGroupMessage> {
        let liveness = self
            .liveness_among(self.child_keys(), &self.state)
            .min(self.state.liveness());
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
        let container_switch = match self.liveness_among([WaydroidKey::Container], &self.state) {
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

impl From<KeyedGroupMessage<VirtualizationGroupKey, WaydroidGroupMessage>>
    for VirtualizationMenuMessage
{
    fn from(keyed: KeyedGroupMessage<VirtualizationGroupKey, WaydroidGroupMessage>) -> Self {
        VirtualizationMenuMessage::WaydroidContainer(keyed.message)
    }
}

impl TryFrom<VirtualizationMenuMessage> for WaydroidGroupMessage {
    type Error = VirtualizationMenuMessage;

    fn try_from(message: VirtualizationMenuMessage) -> Result<Self, VirtualizationMenuMessage> {
        match message {
            VirtualizationMenuMessage::WaydroidContainer(message) => Ok(message),
            other => Err(other),
        }
    }
}
