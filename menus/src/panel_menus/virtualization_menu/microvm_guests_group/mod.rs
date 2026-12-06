use crate::group_indicators::panel_node::ErasedIndicator;
mod guest_tree;
use std::marker::PhantomData;

use crate::group_indicators::{
    panel_node::{ErasedNode, Press, Refresh},
    pressed_row::PressedRow,
    source_placeholder::SourcePlaceholder,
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
        subscribed_snapshot::SubscribedSnapshot,
        toggle_control::SwitchPresses,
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
    fn unit_node<'model>(&'model self, unit: &'model MicrovmUnit) -> ErasedNode<'model> {
        let left_click = match self.unit_switches.get(&unit.instance_name) {
            Some(unit_switch) => unit_switch.switch_press(
                MicrovmGuestsInteraction::UnitSwitchPressed(unit.instance_name.clone()),
            ),
            None => Press::Inert,
        };
        match self.managed_running_guest(unit) {
            Some(machine) => ErasedIndicator(PressedRow {
                row: MicrovmGuestIndicator { machine },
                left_click,
            })
            .into(),
            None => ErasedIndicator(PressedRow {
                row: MicrovmUnitIndicator {
                    unit,
                    activity: self.unit_activity(unit),
                },
                left_click,
            })
            .into(),
        }
    }

    fn unmanaged_guest_nodes(&self) -> Vec<ErasedNode<'_>> {
        let units = self.unit_listing();
        let managed_by_unit =
            |machine: &MicrovmGuest| units.iter().any(|unit| managed_by(machine, unit));
        if let Some(detail) = self.detail.get() {
            return detail
                .details
                .iter()
                .filter(|machine| !managed_by_unit(machine))
                .map(|machine| {
                    ErasedIndicator(PressedRow {
                        row: MicrovmGuestIndicator { machine },
                        left_click: match power_button_socket(machine) {
                            Some(api_socket) => Press::Stops {
                                does: POWER_BUTTON_HINT,
                                interaction: MicrovmGuestsInteraction::PressPowerButton(
                                    machine.hypervisor,
                                    api_socket.clone(),
                                ),
                            },
                            None => Press::Inert,
                        },
                    })
                    .into()
                })
                .collect();
        }
        let Some(listings) = self.listings.get() else {
            return vec![
                ErasedIndicator(SourcePlaceholder {
                    snapshot: &self.listings,
                    glyph: microvm_glyph(),
                    refresh: Refresh::Unrefreshable,
                    source: PhantomData,
                })
                .into(),
            ];
        };
        listings
            .listings
            .iter()
            .filter(|listing| {
                !units
                    .iter()
                    .any(|unit| unit.instance_name == listing.machine_name)
            })
            .map(|listing| ErasedIndicator(MicrovmGuestListingIndicator { listing }).into())
            .collect()
    }
}
