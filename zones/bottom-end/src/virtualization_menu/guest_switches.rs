use std::{collections::BTreeMap, mem::take};

use iced::{Subscription, Task};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{BusLink, Liveness, NodeStateMessage, press_states::PressOffer},
    unit_switch::{UnitSwitch, UnitSwitchFace, UnitSwitchMessage},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_keys::guest_indicators::GuestName,
};
use sottomano_system_readings::{
    system_protocol_clients::dbus_desktop_buses::{ScopeBus, SystemBus},
    systemd_units_journal::{ScopedSystemdUnit, SystemdUnitScope, unit_active_state::UnitActivity},
};

#[derive(Default)]
pub struct GuestSwitches {
    pub switches: BTreeMap<GuestName, UnitSwitch>,
}

#[derive(Debug, Clone)]
pub struct GuestSwitchDelivery {
    pub guest_name: GuestName,
    pub message: UnitSwitchMessage,
}

impl GuestSwitches {
    pub fn adopt_units(
        &mut self,
        unit_names: BTreeMap<GuestName, String>,
        face: &UnitSwitchFace,
        system_bus: &BusLink<SystemBus>,
    ) {
        let mut previous = take(&mut self.switches);
        self.switches = unit_names
            .into_iter()
            .map(|(guest_name, unit_name)| {
                let unit = ScopedSystemdUnit {
                    scope: SystemdUnitScope::SystemWide,
                    unit_name,
                };
                let unit_switch = match previous.remove(&guest_name) {
                    Some(mut kept_switch) => {
                        kept_switch.adopt_unit(unit);
                        kept_switch
                    }
                    None => UnitSwitch::new(
                        unit,
                        face.clone(),
                        system_bus.clone().into_scope(ScopeBus::SystemWide),
                    ),
                };
                (guest_name, unit_switch)
            })
            .collect();
    }

    pub fn adopt_buses(&mut self, message: &NodeStateMessage) {
        self.switches
            .values_mut()
            .for_each(|unit_switch| unit_switch.adopt_buses(message));
    }

    #[must_use]
    pub fn activity(&self, guest_name: &str) -> Option<UnitActivity> {
        self.switches.get(guest_name)?.activity()
    }

    #[must_use]
    pub fn press_offer(&self, guest_name: &str) -> PressOffer<UnitActivity> {
        match self.activity(guest_name) {
            Some(activity) => PressOffer::Offered(activity),
            None => PressOffer::Unoffered,
        }
    }

    pub fn press(&mut self, guest_name: GuestName) -> Task<GuestSwitchDelivery> {
        let Some(unit_switch) = self.switches.get_mut(&guest_name) else {
            return Task::none();
        };
        unit_switch.press().map(move |message| GuestSwitchDelivery {
            guest_name: guest_name.clone(),
            message,
        })
    }

    pub fn receive(
        &mut self,
        delivery: GuestSwitchDelivery,
        clock: Clock,
    ) -> Task<GuestSwitchDelivery> {
        let GuestSwitchDelivery {
            guest_name,
            message,
        } = delivery;
        let Some(unit_switch) = self.switches.get_mut(&guest_name) else {
            return Task::none();
        };
        unit_switch
            .update(message, clock)
            .map(move |message| GuestSwitchDelivery {
                guest_name: guest_name.clone(),
                message,
            })
    }

    pub fn subscription(
        &self,
        guest_liveness: impl Fn(&GuestName) -> Liveness,
    ) -> Subscription<GuestSwitchDelivery> {
        Subscription::batch(
            self.switches
                .iter()
                .filter(|(guest_name, _unit_switch)| guest_liveness(guest_name) != Liveness::Closed)
                .map(|(guest_name, unit_switch)| {
                    unit_switch.subscription().with(guest_name.clone()).map(
                        |(guest_name, message)| GuestSwitchDelivery {
                            guest_name,
                            message,
                        },
                    )
                }),
        )
    }
}
