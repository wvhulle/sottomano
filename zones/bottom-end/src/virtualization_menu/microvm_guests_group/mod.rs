use std::collections::BTreeMap;

use sottomano_panel_nodes::group_indicators::node_tree::{
    GroupNode, KeyedGroupMessage, ListedIndicator, group_state_changed, replace_indicators,
};
use sottomano_surfaces::{
    glyph_icons::icon_glyph::IconGlyph, menu_handles::menu_group_keys::VirtualizationGroupKey,
    shell_theme::engaged_looks::status_glyph,
};

use crate::virtualization_menu::{VirtualizationMenu, menu_routing::VirtualizationMenuMessage};
pub mod microvm_guest_indicator;
mod microvm_guest_record;
use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use iced::{Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, ChildEvent, DrawPlacement, GroupHeadline, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage, NodeValue,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::guest_indicators::GuestName,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    Source,
    microvm_guests::{
        EnclosingUnit, MicrovmGuest, MicrovmGuestListing, MicrovmGuestListingsSource,
        MicrovmGuestsSource, MicrovmProbe, MicrovmProbeSource, MicrovmUnit, MicrovmUnits,
        MicrovmUnitsSource,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{
    microvm_guest_indicator::{MICROVM_SWITCH_FACE, MicrovmGuestIndicator, MicrovmGuestMessage},
    microvm_guest_record::{ManagedGuest, MicrovmRecord},
};
use super::guest_switches::{GuestSwitchDelivery, GuestSwitches};

fn managed_by(machine: &MicrovmGuest, unit: &MicrovmUnit) -> bool {
    matches!(&machine.enclosing_unit, EnclosingUnit::Service(unit_name) if *unit_name == unit.unit_name)
}

#[derive(Default)]
pub struct MicrovmReadings {
    pub probe: LatestSourceValue<MicrovmProbeSource>,
    pub listings: LatestSourceValue<MicrovmGuestListingsSource>,
    pub detail: LatestSourceValue<MicrovmGuestsSource>,
    pub units: LatestSourceValue<MicrovmUnitsSource>,
    pub switches: GuestSwitches,
}

pub struct MicrovmGuestsGroup {
    pub readings: MicrovmReadings,
    pub system_bus: BusLink<SystemBus>,
    pub indicators: BTreeMap<GuestName, Box<dyn IndicatorNode<MicrovmGuestsGroup>>>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum MicrovmGuestsMessage {
    Probe(Result<MicrovmProbe, <MicrovmProbeSource as Source>::SourceError>),
    Listings(Result<Vec<MicrovmGuestListing>, <MicrovmGuestListingsSource as Source>::SourceError>),
    Machines(Result<Vec<MicrovmGuest>, <MicrovmGuestsSource as Source>::SourceError>),
    Units(Result<MicrovmUnits, <MicrovmUnitsSource as Source>::SourceError>),
    Switch(GuestSwitchDelivery),
    Indicator(KeyedChildEvent<GuestName, MicrovmGuestMessage>),
    State(NodeStateMessage),
}

impl Default for MicrovmGuestsGroup {
    fn default() -> Self {
        Self {
            readings: MicrovmReadings::default(),
            system_bus: BusLink::Connecting,
            indicators: BTreeMap::new(),
            state: GroupState::default(),
        }
    }
}

impl From<KeyedChildEvent<GuestName, MicrovmGuestMessage>> for MicrovmGuestsMessage {
    fn from(event: KeyedChildEvent<GuestName, MicrovmGuestMessage>) -> Self {
        MicrovmGuestsMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for MicrovmGuestsMessage {
    fn from(message: NodeStateMessage) -> Self {
        MicrovmGuestsMessage::State(message)
    }
}

impl Index<GuestName> for MicrovmGuestsGroup {
    type Output = dyn IndicatorNode<MicrovmGuestsGroup>;

    fn index(&self, key: GuestName) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for MicrovmGuestsGroup {
    type ChildKey = GuestName;
    type Child = dyn IndicatorNode<MicrovmGuestsGroup>;
    type ChildMessage = MicrovmGuestMessage;
    type ChildInput<'parent> = &'parent MicrovmReadings;
    type Message = MicrovmGuestsMessage;

    fn child_keys(&self) -> impl Iterator<Item = GuestName> {
        self.indicators.keys().cloned()
    }
}

impl Display for MicrovmGuestsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::MicrovmGuests.title())
    }
}

impl MicrovmGuestsGroup {
    fn status_look(&self) -> StatusLook {
        match self.readings.probe.get() {
            Some(probe) if probe.running_count > 0 => StatusLook::default(),
            Some(_) | None => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }

    fn reconcile_guests(&mut self, group_key: VirtualizationGroupKey) {
        let units: &[MicrovmUnit] = match self.readings.units.get() {
            Some(units) => &units.units,
            None => &[],
        };
        let managed_by_unit =
            |machine: &MicrovmGuest| units.iter().any(|unit| managed_by(machine, unit));
        let unit_records = units.iter().map(|unit| MicrovmRecord::Unit {
            unit: unit.clone(),
            managed_guest: match self
                .readings
                .detail
                .get()
                .and_then(|detail| detail.iter().find(|machine| managed_by(machine, unit)))
            {
                Some(machine) => ManagedGuest::Running(Box::new(machine.clone())),
                None => ManagedGuest::NotRunning,
            },
        });
        let unmanaged_records: Vec<MicrovmRecord> = match self.readings.detail.get() {
            Some(detail) => detail
                .iter()
                .filter(|machine| !managed_by_unit(machine))
                .cloned()
                .map(Box::new)
                .map(MicrovmRecord::Guest)
                .collect(),
            None => match self.readings.listings.get() {
                Some(listings) => listings
                    .iter()
                    .filter(|listing| {
                        !units
                            .iter()
                            .any(|unit| unit.instance_name == listing.machine_name)
                    })
                    .cloned()
                    .map(MicrovmRecord::Listed)
                    .collect(),
                None => Vec::new(),
            },
        };
        let guests = unit_records
            .chain(unmanaged_records)
            .map(|record| {
                (
                    GuestName::from(record.name()),
                    MicrovmGuestIndicator::from(record),
                )
            })
            .collect();
        let unit_names = units
            .iter()
            .map(|unit| {
                (
                    GuestName::from(unit.instance_name.clone()),
                    unit.unit_name.clone(),
                )
            })
            .collect();
        self.readings
            .switches
            .adopt_units(unit_names, &MICROVM_SWITCH_FACE, &self.system_bus);
        replace_indicators(&mut self.indicators, guests, &group_key, &self.state);
    }
}

impl GroupNode for MicrovmGuestsGroup {
    type Parent = VirtualizationMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                MicrovmGuestIndicator::discovered_glyph(),
                "Each guest",
                MicrovmGuestIndicator::listed_sections(),
            )
            .pressed(&MicrovmGuestIndicator::listed_unit_presses())
            .pressed(&MicrovmGuestIndicator::listed_button_presses()),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input(&self, (): ()) -> &MicrovmReadings {
        &self.readings
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Feather(Weight::Regular).into()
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
            value: HeadlineValue::Shown(
                NodeValue::from(&self.readings.units).view(config, |_reading| Space::new().into()),
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &VirtualizationGroupKey,
        message: MicrovmGuestsMessage,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MicrovmGuestsMessage> {
        match message {
            MicrovmGuestsMessage::Probe(delivery) => {
                self.readings.probe.receive(delivery, clock);
                NodeAction::None
            }
            MicrovmGuestsMessage::Listings(delivery) => {
                self.readings.listings.receive(delivery, clock);
                self.reconcile_guests(*group_key);
                NodeAction::None
            }
            MicrovmGuestsMessage::Machines(delivery) => {
                self.readings.detail.receive(delivery, clock);
                self.reconcile_guests(*group_key);
                NodeAction::None
            }
            MicrovmGuestsMessage::Units(delivery) => {
                self.readings.units.receive(delivery, clock);
                self.reconcile_guests(*group_key);
                NodeAction::None
            }
            MicrovmGuestsMessage::Switch(delivery) => self
                .readings
                .switches
                .receive(delivery, clock)
                .map(MicrovmGuestsMessage::Switch)
                .into(),
            MicrovmGuestsMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::Node(MicrovmGuestMessage::SwitchPressed),
            }) => self
                .readings
                .switches
                .press(key)
                .map(MicrovmGuestsMessage::Switch)
                .into(),
            MicrovmGuestsMessage::Indicator(KeyedChildEvent { key, event }) => {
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
            MicrovmGuestsMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.readings.switches.adopt_buses(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(&self, _input: (), _config: &Config) -> Subscription<MicrovmGuestsMessage> {
        let switches = self
            .readings
            .switches
            .subscription(|guest_name| self.liveness_among([guest_name.clone()], &self.state))
            .map(MicrovmGuestsMessage::Switch);
        let liveness = self
            .liveness_among(self.child_keys(), &self.state)
            .min(self.state.liveness());
        let listing_feeds = match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => Subscription::batch([
                self.system_bus
                    .subscription(|system_bus| {
                        source_subscription(MicrovmUnitsSource { system_bus })
                    })
                    .map(MicrovmGuestsMessage::Units),
                source_subscription(MicrovmGuestListingsSource).map(MicrovmGuestsMessage::Listings),
            ]),
        };
        let detail_feed = match liveness {
            Liveness::Open => {
                source_subscription(MicrovmGuestsSource).map(MicrovmGuestsMessage::Machines)
            }
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        };
        Subscription::batch([
            source_subscription(MicrovmProbeSource).map(MicrovmGuestsMessage::Probe),
            listing_feeds,
            detail_feed,
            switches,
        ])
    }
}

impl From<KeyedGroupMessage<VirtualizationGroupKey, MicrovmGuestsMessage>>
    for VirtualizationMenuMessage
{
    fn from(keyed: KeyedGroupMessage<VirtualizationGroupKey, MicrovmGuestsMessage>) -> Self {
        VirtualizationMenuMessage::MicrovmGuests(keyed.message)
    }
}

impl TryFrom<VirtualizationMenuMessage> for MicrovmGuestsMessage {
    type Error = VirtualizationMenuMessage;

    fn try_from(message: VirtualizationMenuMessage) -> Result<Self, VirtualizationMenuMessage> {
        match message {
            VirtualizationMenuMessage::MicrovmGuests(message) => Ok(message),
            other => Err(other),
        }
    }
}
