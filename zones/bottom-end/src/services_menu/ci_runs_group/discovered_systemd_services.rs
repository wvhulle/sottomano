use std::sync::Arc;

use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::BusLink;
use sottomano_surfaces::{
    background_runtime::background_work::pushed_subscription,
    hover_cards::latest_source_value::LatestSourceValue,
};
use sottomano_system_readings::{
    Source,
    system_protocol_clients::dbus_desktop_buses::{ScopeBus, SessionBus, SystemBus},
    systemd_units_journal::{
        SystemdUnitScope,
        service_commands::{ServiceCommand, ServiceCommands, ServiceCommandsSource},
    },
};

const DISCOVERED_SCOPES: [SystemdUnitScope; 2] =
    [SystemdUnitScope::UserSession, SystemdUnitScope::SystemWide];

#[derive(Debug, Clone)]
pub struct ScopedServiceCommands {
    pub scope: SystemdUnitScope,
    pub delivery: Result<Arc<ServiceCommands>, <ServiceCommandsSource as Source>::SourceError>,
}

#[derive(Default)]
pub struct DiscoveredSystemdServices {
    user_services: LatestSourceValue<ServiceCommandsSource>,
    system_services: LatestSourceValue<ServiceCommandsSource>,
}

impl DiscoveredSystemdServices {
    pub fn subscription(
        session_bus: &BusLink<SessionBus>,
        system_bus: &BusLink<SystemBus>,
    ) -> Subscription<ScopedServiceCommands> {
        Subscription::batch(DISCOVERED_SCOPES.map(|scope| {
            BusLink::<ScopeBus>::serving_scope(scope, session_bus, system_bus)
                .subscription(|scope_bus| {
                    pushed_subscription(ServiceCommandsSource {
                        scope_bus,
                        systemd_unit_scope: scope,
                    })
                    .with(scope)
                })
                .map(|(scope, delivery)| ScopedServiceCommands { scope, delivery })
        }))
    }

    pub fn receive_pushed(&mut self, scoped_commands: ScopedServiceCommands) {
        self.services_in_mut(scoped_commands.scope)
            .receive_pushed(scoped_commands.delivery);
    }

    fn services_in_mut(
        &mut self,
        scope: SystemdUnitScope,
    ) -> &mut LatestSourceValue<ServiceCommandsSource> {
        match scope {
            SystemdUnitScope::UserSession => &mut self.user_services,
            SystemdUnitScope::SystemWide => &mut self.system_services,
        }
    }

    fn services_in(&self, scope: SystemdUnitScope) -> &LatestSourceValue<ServiceCommandsSource> {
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
