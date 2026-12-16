use std::sync::Arc;

use sottomano_panel_nodes::group_indicators::node_tree::{BusLink, CardedNode};
use sottomano_surfaces::{
    background_runtime::background_work::polled_subscription,
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
};
use sottomano_system_readings::{Source, system_protocol_clients::dbus_desktop_buses::SystemBus};
mod microvm_guest_row;

use std::{collections::BTreeMap, mem::take};

use corredo::popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, Space, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, GroupState, Liveness, NodeAction, NodeStateMessage, NodeValue, PanelItem,
    PanelNode, PinState, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    container_family_snapshots::{FamilyDetails, FamilyListings},
    microvm_guests::{
        EnclosingUnit, MicrovmGuest, MicrovmGuestListing, MicrovmProbe, MicrovmUnit, MicrovmUnits,
    },
};
use sottomano_toml_config::Config;

pub use self::microvm_guest_row::{
    GuestSwitch, ManagedGuest, MicrovmGroupReadings, MicrovmGuestMessage, MicrovmGuestRow,
    MicrovmRecord,
};
use super::reconciled_rows::reconciled_rows;

pub struct MicrovmGuestsGroup {
    pub probe: LatestSourceValue<MicrovmProbe>,
    pub listings: LatestSourceValue<FamilyListings<MicrovmGuestListing>>,
    pub detail: LatestSourceValue<FamilyDetails<MicrovmGuest>>,
    pub units: LatestSourceValue<MicrovmUnits>,
    pub guests: BTreeMap<String, MicrovmGuestRow>,
    pub restored: RestoredStates,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum MicrovmGuestsMessage {
    Probe(Result<Arc<MicrovmProbe>, <MicrovmProbe as Source>::SourceError>),
    Listings(
        Result<
            Arc<FamilyListings<MicrovmGuestListing>>,
            <FamilyListings<MicrovmGuestListing> as Source>::SourceError,
        >,
    ),
    Machines(
        Result<
            Arc<FamilyDetails<MicrovmGuest>>,
            <FamilyDetails<MicrovmGuest> as Source>::SourceError,
        >,
    ),
    Units(Result<Arc<MicrovmUnits>, <MicrovmUnits as Source>::SourceError>),
    Guest(String, MicrovmGuestMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for MicrovmGuestsMessage {
    fn from(message: NodeStateMessage) -> Self {
        MicrovmGuestsMessage::State(message)
    }
}

fn managed_by(machine: &MicrovmGuest, unit: &MicrovmUnit) -> bool {
    matches!(&machine.enclosing_unit, EnclosingUnit::Service(unit_name) if *unit_name == unit.unit_name)
}

fn microvm_glyph() -> IconGlyph {
    Phosphor::Feather(Weight::Regular).into()
}

impl Default for MicrovmGuestsGroup {
    fn default() -> Self {
        Self {
            system_bus: BusLink::Connecting,
            probe: LatestSourceValue::default(),
            listings: LatestSourceValue::default(),
            detail: LatestSourceValue::default(),
            units: LatestSourceValue::default(),
            guests: BTreeMap::new(),
            restored: RestoredStates::default(),
            state: GroupState::from(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::MicrovmGuests,
            )),
        }
    }
}

impl MicrovmGuestsGroup {
    fn group_readings(&self) -> MicrovmGroupReadings<'_> {
        MicrovmGroupReadings {
            units: &self.units,
            detail: &self.detail,
            listings: &self.listings,
        }
    }

    fn status_look(&self) -> StatusLook {
        match self.probe.get() {
            Some(probe) if probe.running_count > 0 => StatusLook::default(),
            Some(_) | None => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }

    #[must_use]
    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, MicrovmGuestsMessage> {
        status_glyph(
            microvm_glyph(),
            self.status_look(),
            config.theme.font.icon_size_px,
        )
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, MicrovmGuestsMessage> {
        NodeValue::from(&self.units).view(config, |_units| Space::new().into())
    }

    fn reconcile_guests(&mut self) -> NodeAction<MicrovmGuestsMessage> {
        let units: &[MicrovmUnit] = match self.units.get() {
            Some(units) => &units.units,
            None => &[],
        };
        let managed_by_unit =
            |machine: &MicrovmGuest| units.iter().any(|unit| managed_by(machine, unit));
        let unit_records = units.iter().map(|unit| MicrovmRecord::Unit {
            unit: unit.clone(),
            managed_guest: match self.detail.get().and_then(|detail| {
                detail
                    .details
                    .iter()
                    .find(|machine| managed_by(machine, unit))
            }) {
                Some(machine) => ManagedGuest::Running(Box::new(machine.clone())),
                None => ManagedGuest::NotRunning,
            },
        });
        let unmanaged_records: Vec<MicrovmRecord> = match self.detail.get() {
            Some(detail) => detail
                .details
                .iter()
                .filter(|machine| !managed_by_unit(machine))
                .cloned()
                .map(Box::new)
                .map(MicrovmRecord::Guest)
                .collect(),
            None => match self.listings.get() {
                Some(listings) => listings
                    .listings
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
        let records: Vec<MicrovmRecord> = unit_records.chain(unmanaged_records).collect();
        let system_bus = self.system_bus.clone();
        self.guests = reconciled_rows(
            take(&mut self.guests),
            records,
            &self.state,
            &self.restored,
            MicrovmRecord::name,
            |row: MicrovmGuestRow, record| row.adopt(record, &system_bus),
            |record: MicrovmRecord, state| MicrovmGuestRow {
                guest_switch: GuestSwitch::new(&record, &system_bus),
                record,
                state,
            },
        );
        NodeAction::None
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, MicrovmGuestsMessage>> {
        self.guests
            .iter()
            .map(|(name, guest)| {
                guest.state.menu_item(
                    guest
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            self.group_readings(),
                            &self.state,
                        )
                        .map(move |message| MicrovmGuestsMessage::Guest(name.clone(), message)),
                    &self.state,
                )
            })
            .collect()
    }

    fn forward_to_guests(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MicrovmGuestsMessage> {
        NodeAction::Batch(
            self.guests
                .iter_mut()
                .map(|(name, guest)| {
                    let name = name.clone();
                    guest
                        .update(
                            MicrovmGuestMessage::State(message.clone()),
                            config,
                            clock,
                            &self.state,
                        )
                        .map(move |message| MicrovmGuestsMessage::Guest(name.clone(), message))
                })
                .collect(),
        )
    }
}

impl PanelNode for MicrovmGuestsGroup {
    type Message = MicrovmGuestsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, MicrovmGuestsMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(glyph_looks(
                        microvm_glyph(),
                        self.status_look(),
                        config.theme.font.icon_size_px,
                    ))
                    .value(self.headline_view(config))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let pinned_group: Vec<Element<'node, _>> = match self.state.pin {
                    PinState::Pinned => vec![
                        PanelItem::new(
                            row![self.icon_view(config), self.headline_view(config)]
                                .spacing(config.theme.spacing.item_gap)
                                .align_y(Alignment::Center)
                                .into(),
                        )
                        .group_view(&self.state, config),
                    ],
                    PinState::Unpinned => Vec::new(),
                };
                Row::with_children(
                    pinned_group.into_iter().chain(
                        self.guests
                            .iter()
                            .filter(|(_name, row)| {
                                row.state.effective_pin(&self.state) == PinState::Pinned
                            })
                            .map(|(name, row)| {
                                row.view(
                                    config,
                                    clock,
                                    DrawPlacement::PanelItem,
                                    self.group_readings(),
                                    &self.state,
                                )
                                .map(move |message| {
                                    MicrovmGuestsMessage::Guest(name.clone(), message)
                                })
                            }),
                    ),
                )
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => row![self.icon_view(config), self.headline_view(config)]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn update(
        &mut self,
        message: MicrovmGuestsMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<MicrovmGuestsMessage> {
        match message {
            MicrovmGuestsMessage::Probe(delivery) => {
                self.probe.receive_polled(delivery, clock);
                NodeAction::None
            }
            MicrovmGuestsMessage::Listings(delivery) => {
                self.listings.receive_polled(delivery, clock);
                self.reconcile_guests()
            }
            MicrovmGuestsMessage::Machines(delivery) => {
                self.detail.receive_polled(delivery, clock);
                self.reconcile_guests()
            }
            MicrovmGuestsMessage::Units(delivery) => {
                self.units.receive_polled(delivery, clock);
                self.reconcile_guests()
            }
            MicrovmGuestsMessage::Guest(name, message) => {
                let Some(guest) = self.guests.get_mut(&name) else {
                    return NodeAction::None;
                };
                guest
                    .update(message, config, clock, &self.state)
                    .map(move |message| MicrovmGuestsMessage::Guest(name.clone(), message))
            }
            MicrovmGuestsMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.system_bus.adopt(&message);

                self.restored.update(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_guests(&message, config, clock),
                ])
            }
            MicrovmGuestsMessage::State(message) => {
                self.system_bus.adopt(&message);

                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_guests(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<MicrovmGuestsMessage> {
        let rows_liveness = || {
            self.guests
                .values()
                .map(|guest| guest.state.liveness(&self.state))
        };
        let listed = self.state.liveness() != Liveness::Closed
            || rows_liveness().any(|liveness| liveness != Liveness::Closed);
        let detailed = self.state.liveness() == Liveness::Open
            || rows_liveness().any(|liveness| liveness == Liveness::Open);
        let listing_feeds = if listed {
            Subscription::batch([
                self.system_bus
                    .subscription(polled_subscription::<MicrovmUnits>)
                    .map(MicrovmGuestsMessage::Units),
                polled_subscription::<FamilyListings<MicrovmGuestListing>>(())
                    .map(MicrovmGuestsMessage::Listings),
            ])
        } else {
            Subscription::none()
        };
        let detail_feed = if detailed {
            polled_subscription::<FamilyDetails<MicrovmGuest>>(())
                .map(MicrovmGuestsMessage::Machines)
        } else {
            Subscription::none()
        };
        Subscription::batch(
            [
                polled_subscription::<MicrovmProbe>(()).map(MicrovmGuestsMessage::Probe),
                listing_feeds,
                detail_feed,
            ]
            .into_iter()
            .chain(self.guests.iter().map(|(name, guest)| {
                guest
                    .subscription(config, &self.state)
                    .with(name.clone())
                    .map(|(name, message)| MicrovmGuestsMessage::Guest(name, message))
            })),
        )
    }
}

impl MicrovmGuestsGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::MicrovmGuests.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        self.guests
            .get(&row.to_string())
            .map(|guest| guest.hover_card(config, clock, self.group_readings(), &self.state))
    }
}
