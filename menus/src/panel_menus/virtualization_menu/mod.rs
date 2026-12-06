use self::{
    cgroup_memory_limits_group::CgroupMemoryLimitsGroupNode,
    container_family_group::ContainerFamilyGroupNode, docker_engines_group::DockerEnginesGroupNode,
    incus_instances_group::IncusInstancesGroupNode, microvm_guests_group::MicrovmGuestsGroupNode,
    nspawn_containers_group::NspawnContainersGroupNode,
    podman_engines_group::PodmanEnginesGroupNode, virtual_machines_group::VirtualMachinesGroupNode,
    waydroid_container_group::WaydroidContainerGroupNode,
};
use crate::{
    group_indicators::panel_node::BoxedNode, group_menus::group_menu_state::GroupMenuState,
};
pub mod apptainer_containers_group;
pub mod cgroup_memory_limits_group;
pub mod container_family_group;
pub mod docker_engines_group;
pub mod engine_container_indicators;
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

use sottomano_toml_config::Config;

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
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
    ) -> Vec<BoxedNode<'model>> {
        vec![
            Box::new(VirtualMachinesGroupNode {
                virtual_machines: &self.virtual_machines_group,
                config,
                node_states,
            }),
            Box::new(ContainerFamilyGroupNode {
                family_group: &self.virtualbox_machines_group,
                config,
                node_states,
            }),
            Box::new(ContainerFamilyGroupNode {
                family_group: &self.vmware_machines_group,
                config,
                node_states,
            }),
            Box::new(MicrovmGuestsGroupNode {
                microvm_guests: &self.microvm_guests_group,
                config,
                node_states,
            }),
            Box::new(IncusInstancesGroupNode {
                incus_instances: &self.incus_instances_group,
                config,
                node_states,
            }),
            Box::new(NspawnContainersGroupNode {
                nspawn_containers: &self.nspawn_containers_group,
                config,
                node_states,
            }),
            Box::new(ContainerFamilyGroupNode {
                family_group: &self.lxc_containers_group,
                config,
                node_states,
            }),
            Box::new(PodmanEnginesGroupNode {
                podman_engines: &self.podman_engines_group,
                config,
                node_states,
            }),
            Box::new(DockerEnginesGroupNode {
                docker_engines: &self.docker_engines_group,
                config,
                node_states,
            }),
            Box::new(ContainerFamilyGroupNode {
                family_group: &self.apptainer_containers_group,
                config,
                node_states,
            }),
            Box::new(WaydroidContainerGroupNode {
                waydroid_container: &self.waydroid_container_group,
                config,
                node_states,
            }),
            Box::new(ContainerFamilyGroupNode {
                family_group: &self.flatpak_sandboxes_group,
                config,
                node_states,
            }),
            Box::new(CgroupMemoryLimitsGroupNode {
                cgroup_memory_limits: &self.cgroup_memory_limits_group,
                config,
                node_states,
            }),
        ]
    }
}
