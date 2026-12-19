use std::collections::HashSet;

use sottomano_ctl::system_ids::ProcessId;
use zbus::OwnedObjectPath;

use crate::systemd_units_journal::machined_machine_registry::{
    MachineClass, RegisteredMachineListing, registered_machine_at, registered_machine_listings,
};

const LIBVIRT_SERVICE_PREFIX: &str = "libvirt";

fn libvirt_virtual_machine_paths(listings: Vec<RegisteredMachineListing>) -> Vec<OwnedObjectPath> {
    listings
        .into_iter()
        .filter(|listing| {
            listing.class() == MachineClass::VirtualMachine
                && listing
                    .registering_service
                    .starts_with(LIBVIRT_SERVICE_PREFIX)
        })
        .map(|listing| listing.machine_path)
        .collect()
}

async fn machine_leader_pid(
    system_bus: &zbus::Connection,
    machine_path: OwnedObjectPath,
) -> Option<ProcessId> {
    let machine = registered_machine_at(system_bus, machine_path.clone())
        .await
        .inspect_err(|machine_failure| {
            tracing::debug!(
                "machined machine {}: {machine_failure}",
                machine_path.as_str()
            );
        })
        .ok()?;
    let leader_pid = machine
        .leader()
        .await
        .inspect_err(|leader_failure| {
            tracing::debug!(
                "machined leader of {}: {leader_failure}",
                machine_path.as_str()
            );
        })
        .ok()?;
    ProcessId::try_from(leader_pid)
        .inspect_err(|not_a_process| {
            tracing::debug!(machine = machine_path.as_str(), error = %not_a_process, "machined leader is no process");
        })
        .ok()
}

pub(crate) async fn libvirt_leader_pids(system_bus: &zbus::Connection) -> HashSet<ProcessId> {
    let listings = match registered_machine_listings(system_bus).await {
        Ok(listings) => listings,
        Err(listing_error) => {
            tracing::debug!("machined listing: {listing_error}");
            return HashSet::new();
        }
    };
    let mut leader_pids = HashSet::new();
    for machine_path in libvirt_virtual_machine_paths(listings) {
        if let Some(leader_pid) = machine_leader_pid(system_bus, machine_path).await {
            leader_pids.insert(leader_pid);
        }
    }
    leader_pids
}
