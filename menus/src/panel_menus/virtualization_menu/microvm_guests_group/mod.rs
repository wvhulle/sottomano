mod microvm_guest_row;
use iced::Element;
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_toml_config::Config;

use self::microvm_guest_row::MicrovmGuestRow;
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
            source_node::SourceNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
};
mod microvm_guest_indicators;

use std::{borrow::Cow, collections::BTreeMap, mem::take, path::PathBuf};

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{own_bus_snapshot_subscription, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::IndicatorGroupFamily,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_commands::{
    microvm_guests::press_guest_power_button, sink_write_errors::GuestPowerError,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    container_family_snapshots::{FamilyDetails, FamilyListings},
    microvm_guests::{
        EnclosingUnit, MicrovmGuest, MicrovmGuestListing, MicrovmProbe, MicrovmUnit, MicrovmUnits,
        hypervisor_command_lines::MicrovmHypervisor, power_button_socket,
    },
    systemd_units_journal::{ScopedSystemdUnit, SystemdUnitScope, unit_active_state::UnitActivity},
};

use self::microvm_guest_indicators::{
    MicrovmGuestIndicator, MicrovmGuestListingIndicator, MicrovmUnitIndicator,
};
use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        subscribed_snapshot::SubscribedSnapshot,
        toggle_control::{SwitchPosition, SwitchPresses},
        unit_switch::{UnitSwitch, UnitSwitchFace, UnitSwitchMessage},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

const POWER_BUTTON_HINT: &str = "press the guest's power button";
const MICROVM_SWITCH_FACE: UnitSwitchFace = UnitSwitchFace {
    name: Cow::Borrowed("microvm.nix guest"),
    icon: Phosphor::Lightning(Weight::Regular),
    presses: SwitchPresses {
        turning_on: "start the microVM",
        turning_off: "stop the microVM",
    },
};

fn managed_by(machine: &MicrovmGuest, unit: &MicrovmUnit) -> bool {
    matches!(&machine.enclosing_unit, EnclosingUnit::Service(unit_name) if *unit_name == unit.unit_name)
}

#[derive(Default)]
pub struct MicrovmGuestsGroup {
    probe: SubscribedSnapshot<MicrovmProbe>,
    listings: SubscribedSnapshot<FamilyListings<MicrovmGuestListing>>,
    detail: SubscribedSnapshot<FamilyDetails<MicrovmGuest>>,
    units: SubscribedSnapshot<MicrovmUnits>,
    unit_switches: BTreeMap<String, UnitSwitch>,
}

#[derive(Debug)]
pub enum MicrovmGuestsMessage {
    Probe(SnapshotDelivery<MicrovmProbe>),
    Listings(SnapshotDelivery<FamilyListings<MicrovmGuestListing>>),
    Machines(SnapshotDelivery<FamilyDetails<MicrovmGuest>>),
    Units(SnapshotDelivery<MicrovmUnits>),
    Switch(String, UnitSwitchMessage),
    PowerButtonRefused(GuestPowerError),
}

#[derive(Debug, Clone)]
pub enum MicrovmGuestsInteraction {
    PressPowerButton(MicrovmHypervisor, PathBuf),
    UnitSwitchPressed(String),
}

impl MicrovmGuestsGroup {
    pub fn subscription(&self) -> Subscription<MicrovmGuestsMessage> {
        snapshot_subscription::<MicrovmProbe>(()).map(MicrovmGuestsMessage::Probe)
    }

    fn listing_sources() -> Subscription<PanelMenusMessage> {
        Subscription::batch([
            own_bus_snapshot_subscription::<MicrovmUnits, ()>((), |buses, ()| buses)
                .map(MicrovmGuestsMessage::Units),
            snapshot_subscription::<FamilyListings<MicrovmGuestListing>>(())
                .map(MicrovmGuestsMessage::Listings),
        ])
        .map(PanelMenusMessage::from)
    }

    fn guest_sources(&self) -> Subscription<PanelMenusMessage> {
        let unit_switch_subscriptions =
            self.unit_switches
                .iter()
                .map(|(instance_name, unit_switch)| {
                    unit_switch
                        .own_bus_subscription()
                        .with(instance_name.clone())
                        .map(|(instance_name, switch_message)| {
                            MicrovmGuestsMessage::Switch(instance_name, switch_message)
                        })
                });
        Subscription::batch(
            [snapshot_subscription::<FamilyDetails<MicrovmGuest>>(())
                .map(MicrovmGuestsMessage::Machines)]
            .into_iter()
            .chain(unit_switch_subscriptions),
        )
        .map(PanelMenusMessage::from)
    }

    pub fn update(
        &mut self,
        message: MicrovmGuestsMessage,
        clock: Clock,
    ) -> Task<MicrovmGuestsMessage> {
        match message {
            MicrovmGuestsMessage::Probe(delivery) => {
                self.probe.receive(delivery, clock);
                Task::none()
            }
            MicrovmGuestsMessage::Listings(delivery) => {
                self.listings.receive(delivery, clock);
                Task::none()
            }
            MicrovmGuestsMessage::Machines(delivery) => {
                self.detail.receive(delivery, clock);
                Task::none()
            }
            MicrovmGuestsMessage::Units(delivery) => {
                self.units.receive(delivery, clock);
                self.adopt_unit_switches();
                Task::none()
            }
            MicrovmGuestsMessage::Switch(instance_name, switch_message) => self
                .unit_switch_task(instance_name, |unit_switch| {
                    unit_switch.update(switch_message, clock)
                }),
            MicrovmGuestsMessage::PowerButtonRefused(refusal) => {
                tracing::warn!("microvm power button: {refusal}");
                Task::none()
            }
        }
    }

    pub fn interact(
        &mut self,
        interaction: MicrovmGuestsInteraction,
    ) -> Task<MicrovmGuestsMessage> {
        match interaction {
            MicrovmGuestsInteraction::UnitSwitchPressed(instance_name) => {
                self.unit_switch_task(instance_name, UnitSwitch::press)
            }
            MicrovmGuestsInteraction::PressPowerButton(hypervisor, api_socket) => {
                Task::future(async move {
                    press_guest_power_button(hypervisor, &api_socket)
                        .await
                        .err()
                })
                .and_then(|refusal| Task::done(MicrovmGuestsMessage::PowerButtonRefused(refusal)))
            }
        }
    }

    fn adopt_unit_switches(&mut self) {
        let mut previous_switches = take(&mut self.unit_switches);
        self.unit_switches = self
            .units
            .get()
            .into_iter()
            .flat_map(|units| units.units.iter())
            .map(|unit| {
                let unit_switch = previous_switches
                    .remove(&unit.instance_name)
                    .unwrap_or_else(|| {
                        UnitSwitch::new(
                            ScopedSystemdUnit {
                                scope: SystemdUnitScope::SystemWide,
                                unit_name: unit.unit_name.clone(),
                            },
                            MICROVM_SWITCH_FACE,
                        )
                    });
                (unit.instance_name.clone(), unit_switch)
            })
            .collect();
    }

    fn unit_switch_task(
        &mut self,
        instance_name: String,
        change: impl FnOnce(&mut UnitSwitch) -> Task<UnitSwitchMessage>,
    ) -> Task<MicrovmGuestsMessage> {
        let Some(unit_switch) = self.unit_switches.get_mut(&instance_name) else {
            return Task::none();
        };
        change(unit_switch).map(move |switch_message| {
            MicrovmGuestsMessage::Switch(instance_name.clone(), switch_message)
        })
    }

    fn unit_listing(&self) -> &[MicrovmUnit] {
        self.units
            .get()
            .map(|units| units.units.as_slice())
            .unwrap_or_default()
    }

    fn unit_activity(&self, unit: &MicrovmUnit) -> UnitActivity {
        self.unit_switches
            .get(&unit.instance_name)
            .and_then(UnitSwitch::activity)
            .unwrap_or(UnitActivity::Stopped)
    }

    fn managed_running_guest(&self, unit: &MicrovmUnit) -> Option<&MicrovmGuest> {
        self.detail
            .get()?
            .details
            .iter()
            .find(|machine| managed_by(machine, unit))
    }

    fn indicator_rows(&self) -> Vec<GroupIndicator<'_>> {
        [
            self.units.indicator_rows(
                |units| units.units.iter().map(|unit| self.unit_row(unit)).collect(),
                microvm_glyph(),
            ),
            self.unmanaged_guest_rows(self.unit_listing()),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn unit_row<'view>(&'view self, unit: &'view MicrovmUnit) -> GroupIndicator<'view> {
        let row = match self.managed_running_guest(unit) {
            Some(machine) => MicrovmGuestIndicator { machine }
                .indicator()
                .with_hover_card(Box::new(move |clock| {
                    self.detail
                        .hover_card_with(MicrovmGuestIndicator { machine }.hover_card(clock))
                })),
            None => MicrovmUnitIndicator {
                unit,
                activity: self.unit_activity(unit),
            }
            .indicator()
            .with_hover_card(Box::new(move |_| {
                let activity = self.unit_activity(unit);
                self.units
                    .hover_card_with(MicrovmUnitIndicator { unit, activity }.hover_card())
            })),
        };
        match self.unit_switches.get(&unit.instance_name) {
            Some(unit_switch) => unit_switch.attach_switch_press(
                row,
                MicrovmGuestsInteraction::UnitSwitchPressed(unit.instance_name.clone()),
            ),
            None => row,
        }
    }

    fn unmanaged_guest_rows<'view>(
        &'view self,
        units: &'view [MicrovmUnit],
    ) -> Vec<GroupIndicator<'view>> {
        let managed_by_unit =
            |machine: &MicrovmGuest| units.iter().any(|unit| managed_by(machine, unit));
        if let Some(detail) = self.detail.get() {
            return detail
                .details
                .iter()
                .filter(|machine| !managed_by_unit(machine))
                .map(|machine| {
                    let row = MicrovmGuestIndicator { machine }
                        .indicator()
                        .with_hover_card(Box::new(move |clock| {
                            self.detail.hover_card_with(
                                MicrovmGuestIndicator { machine }.hover_card(clock),
                            )
                        }));
                    match power_button_socket(machine) {
                        Some(api_socket) => row.on_stop_press(
                            POWER_BUTTON_HINT,
                            MicrovmGuestsInteraction::PressPowerButton(
                                machine.hypervisor,
                                api_socket.clone(),
                            ),
                        ),
                        None => row.inert_switch(SwitchPosition::On),
                    }
                })
                .collect();
        }
        self.listings.indicator_rows(
            |listings| {
                listings
                    .listings
                    .iter()
                    .filter(|listing| {
                        !units
                            .iter()
                            .any(|unit| unit.instance_name == listing.machine_name)
                    })
                    .map(|listing| {
                        MicrovmGuestListingIndicator { listing }
                            .indicator()
                            .with_hover_card(Box::new(move |_| {
                                self.listings
                                    .hover_card_with(MicrovmGuestListingIndicator::hover_card())
                            }))
                    })
                    .collect()
            },
            microvm_glyph(),
        )
    }
}

impl MicrovmGuestsGroup {
    fn shown_status_look(&self) -> StatusLook {
        if self
            .probe
            .get()
            .is_some_and(|probe| probe.running_count > 0)
        {
            StatusLook::default()
        } else {
            StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            }
        }
    }
}

fn microvm_glyph() -> IconGlyph {
    Phosphor::Feather(Weight::Regular).into()
}

impl MicrovmGuestsGroup {
    fn group_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.indicator_rows()
    }
}

#[derive(Clone, Copy)]
pub struct MicrovmGuestsGroupNode<'model> {
    pub microvm_guests: &'model MicrovmGuestsGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> MicrovmGuestsGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::MicrovmGuests)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::MicrovmGuests.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::MicrovmGuests,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::MicrovmGuests.title(),
                microvm_glyph(),
            )
            .with_status_look(self.microvm_guests.shown_status_look()),
        )
    }
}

impl<'model> PanelNode<'model> for MicrovmGuestsGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        MicrovmGuestsGroup::listing_sources()
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        group
            .microvm_guests
            .group_rows()
            .into_iter()
            .map(|indicator| Box::new(MicrovmGuestRow { group, indicator }) as BoxedNode<'model>)
            .chain([Box::new(SourceNode {
                key: NodeKey::Source {
                    owner: Box::new(self.key()),
                    source: "MicrovmGuests rows",
                },
                liveness: Liveness::Pinned,
                subscribe: move || group.microvm_guests.guest_sources(),
            }) as BoxedNode<'model>])
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
