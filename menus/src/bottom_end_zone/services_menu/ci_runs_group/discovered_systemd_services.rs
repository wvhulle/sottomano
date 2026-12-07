use iced::Subscription;
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::{
    SnapshotDelivery,
    system_protocol_clients::dbus_desktop_buses::{DesktopBuses, OnBus},
    systemd_units_journal::{
        SystemdUnitScope,
        service_commands::{ServiceCommand, ServiceCommands},
    },
};

use crate::group_indicators::{
    node_tree::{BusLink, NodeFeed},
    subscribed_snapshot::SubscribedSnapshot,
};

const DISCOVERED_SCOPES: [SystemdUnitScope; 2] =
    [SystemdUnitScope::UserSession, SystemdUnitScope::SystemWide];

#[derive(Debug, Clone)]
pub struct ScopedServiceCommands {
    pub scope: SystemdUnitScope,
    pub delivery: SnapshotDelivery<ServiceCommands>,
}

#[derive(Default)]
pub struct DiscoveredSystemdServices {
    user_services: SubscribedSnapshot<ServiceCommands>,
    system_services: SubscribedSnapshot<ServiceCommands>,
}

impl DiscoveredSystemdServices {
    pub fn subscription(
        desktop_buses: &BusLink<DesktopBuses>,
    ) -> Subscription<ScopedServiceCommands> {
        Subscription::batch(DISCOVERED_SCOPES.map(|scope| {
            NodeFeed::keyed_on_bus::<ServiceCommands, _, SystemdUnitScope>(
                desktop_buses,
                scope,
                |buses, scope| OnBus {
                    bus: scope.scope_bus(&buses),
                    inputs: scope,
                },
                |scope, delivery| ScopedServiceCommands { scope, delivery },
            )
            .subscription()
        }))
    }

    pub fn receive(&mut self, scoped_commands: ScopedServiceCommands, clock: Clock) {
        self.services_in_mut(scoped_commands.scope)
            .receive(scoped_commands.delivery, clock);
    }

    fn services_in_mut(
        &mut self,
        scope: SystemdUnitScope,
    ) -> &mut SubscribedSnapshot<ServiceCommands> {
        match scope {
            SystemdUnitScope::UserSession => &mut self.user_services,
            SystemdUnitScope::SystemWide => &mut self.system_services,
        }
    }

    fn services_in(&self, scope: SystemdUnitScope) -> &SubscribedSnapshot<ServiceCommands> {
        match scope {
            SystemdUnitScope::UserSession => &self.user_services,
            SystemdUnitScope::SystemWide => &self.system_services,
        }
    }

    pub fn discovered<Discovered: 'static>(
        &self,
        discover: fn(SystemdUnitScope, &ServiceCommand) -> Option<Discovered>,
    ) -> impl Iterator<Item = Discovered> + '_ {
        DISCOVERED_SCOPES.into_iter().flat_map(move |scope| {
            self.services_in(scope)
                .get()
                .into_iter()
                .flat_map(|listed| listed.services.iter())
                .filter_map(move |command| discover(scope, command))
        })
    }
}
