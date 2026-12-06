pub mod switched_container;
use crate::group_indicators::panel_node::{ErasedGroup, ErasedNode};
pub mod apptainer_containers_group;
pub mod cgroup_memory_limits_group;
pub mod container_family_group;
pub mod docker_engines_group;
pub mod engine_containers;
pub mod flatpak_sandboxes_group;
pub mod incus_instances_group;
pub mod lxc_containers_group;
pub mod menu_routing;
pub mod microvm_guests_group;
pub mod nspawn_containers_group;
pub mod podman_engines_group;
pub mod virtual_machines_group;
pub mod virtualbox_machines_group;
pub mod vmware_machines_group;
pub mod waydroid_container_group;

use self::{
    apptainer_containers_group::ApptainerContainersGroup,
    cgroup_memory_limits_group::CgroupMemoryLimitsGroup, docker_engines_group::DockerEnginesGroup,
    flatpak_sandboxes_group::FlatpakSandboxesGroup, incus_instances_group::IncusInstancesGroup,
    lxc_containers_group::LxcContainersGroup, microvm_guests_group::MicrovmGuestsGroup,
    nspawn_containers_group::NspawnContainersGroup, podman_engines_group::PodmanEnginesGroup,
    virtual_machines_group::VirtualMachinesGroup,
    virtualbox_machines_group::VirtualBoxMachinesGroup, vmware_machines_group::VmwareMachinesGroup,
    waydroid_container_group::WaydroidContainerGroup,
};

#[derive(Default)]
pub struct VirtualizationMenu {
    pub virtual_machines_group: VirtualMachinesGroup,
    pub virtualbox_machines_group: VirtualBoxMachinesGroup,
    pub vmware_machines_group: VmwareMachinesGroup,
    pub microvm_guests_group: MicrovmGuestsGroup,
    pub incus_instances_group: IncusInstancesGroup,
    pub nspawn_containers_group: NspawnContainersGroup,
    pub lxc_containers_group: LxcContainersGroup,
    pub podman_engines_group: PodmanEnginesGroup,
    pub docker_engines_group: DockerEnginesGroup,
    pub apptainer_containers_group: ApptainerContainersGroup,
    pub waydroid_container_group: WaydroidContainerGroup,
    pub flatpak_sandboxes_group: FlatpakSandboxesGroup,
    pub cgroup_memory_limits_group: CgroupMemoryLimitsGroup,
}

impl VirtualizationMenu {}

impl VirtualizationMenu {
    #[must_use]
    pub fn group_nodes(&self) -> Vec<ErasedNode<'_>> {
        vec![
            ErasedGroup(&self.virtual_machines_group).into(),
            ErasedGroup(&self.virtualbox_machines_group).into(),
            ErasedGroup(&self.vmware_machines_group).into(),
            ErasedGroup(&self.microvm_guests_group).into(),
            ErasedGroup(&self.incus_instances_group).into(),
            ErasedGroup(&self.nspawn_containers_group).into(),
            ErasedGroup(&self.lxc_containers_group).into(),
            ErasedGroup(&self.podman_engines_group).into(),
            ErasedGroup(&self.docker_engines_group).into(),
            ErasedGroup(&self.apptainer_containers_group).into(),
            ErasedGroup(&self.waydroid_container_group).into(),
            ErasedGroup(&self.flatpak_sandboxes_group).into(),
            ErasedGroup(&self.cgroup_memory_limits_group).into(),
        ]
    }
}
