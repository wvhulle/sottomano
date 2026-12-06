pub mod apptainer_containers_group;
pub mod cgroup_memory_limits_group;
pub mod container_family_group;
pub mod docker_engines_group;
pub mod engine_container_row;
pub mod engine_containers;
pub mod flatpak_sandboxes_group;
pub mod incus_instances_group;
pub mod lxc_containers_group;
pub mod menu_routing;
pub mod microvm_guests_group;
pub mod nspawn_containers_group;
pub mod podman_engines_group;
pub mod reconciled_rows;
pub mod row_power;
pub mod virtual_machines_group;
pub mod virtualbox_machines_group;
pub mod vmware_machines_group;
pub mod waydroid_container_group;

use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::IndicatorKey,
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_toml_config::Config;

use self::{
    apptainer_containers_group::ApptainerContainersGroup,
    cgroup_memory_limits_group::CgroupMemoryLimitsGroup, docker_engines_group::DockerEnginesGroup,
    flatpak_sandboxes_group::FlatpakSandboxesGroup, incus_instances_group::IncusInstancesGroup,
    lxc_containers_group::LxcContainersGroup, menu_routing::VirtualizationMenuMessage,
    microvm_guests_group::MicrovmGuestsGroup, nspawn_containers_group::NspawnContainersGroup,
    podman_engines_group::PodmanEnginesGroup, virtual_machines_group::VirtualMachinesGroup,
    virtualbox_machines_group::VirtualBoxMachinesGroup, vmware_machines_group::VmwareMachinesGroup,
    waydroid_container_group::WaydroidContainerGroup,
};
use crate::group_indicators::node_tree::{NodeCard, NodePlace, PanelNode};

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

impl Default for VirtualizationMenu {
    fn default() -> Self {
        Self {
            virtual_machines_group: VirtualMachinesGroup::default(),
            virtualbox_machines_group: VirtualBoxMachinesGroup::default(),
            vmware_machines_group: VmwareMachinesGroup::default(),
            microvm_guests_group: MicrovmGuestsGroup::default(),
            incus_instances_group: IncusInstancesGroup::default(),
            nspawn_containers_group: NspawnContainersGroup::default(),
            lxc_containers_group: LxcContainersGroup::default(),
            podman_engines_group: PodmanEnginesGroup::default(),
            docker_engines_group: DockerEnginesGroup::default(),
            apptainer_containers_group: ApptainerContainersGroup::default(),
            waydroid_container_group: WaydroidContainerGroup::default(),
            flatpak_sandboxes_group: FlatpakSandboxesGroup::default(),
            cgroup_memory_limits_group: CgroupMemoryLimitsGroup::default(),
        }
    }
}

impl VirtualizationMenu {
    fn group_views<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Vec<Element<'node, VirtualizationMenuMessage>> {
        vec![
            self.virtual_machines_group
                .view(config, clock, place)
                .map(VirtualizationMenuMessage::VirtualMachines),
            self.virtualbox_machines_group
                .view(config, clock, place)
                .map(VirtualizationMenuMessage::VirtualBoxMachines),
            self.vmware_machines_group
                .view(config, clock, place)
                .map(VirtualizationMenuMessage::VmwareMachines),
            self.microvm_guests_group
                .view(config, clock, place)
                .map(VirtualizationMenuMessage::MicrovmGuests),
            self.incus_instances_group
                .view(config, clock, place)
                .map(VirtualizationMenuMessage::IncusInstances),
            self.nspawn_containers_group
                .view(config, clock, place)
                .map(VirtualizationMenuMessage::NspawnContainers),
            self.lxc_containers_group
                .view(config, clock, place)
                .map(VirtualizationMenuMessage::LxcContainers),
            self.podman_engines_group
                .view(config, clock, place)
                .map(VirtualizationMenuMessage::PodmanEngines),
            self.docker_engines_group
                .view(config, clock, place)
                .map(VirtualizationMenuMessage::DockerEngines),
            self.apptainer_containers_group
                .view(config, clock, place)
                .map(VirtualizationMenuMessage::ApptainerContainers),
            self.waydroid_container_group
                .view(config, clock, place)
                .map(VirtualizationMenuMessage::WaydroidContainer),
            self.flatpak_sandboxes_group
                .view(config, clock, place)
                .map(VirtualizationMenuMessage::FlatpakSandboxes),
            self.cgroup_memory_limits_group
                .view(config, clock, place)
                .map(VirtualizationMenuMessage::CgroupMemoryLimits),
        ]
    }

    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> NodeCard {
        let row = &NodeName::Named(key.name.clone());
        match key.group.family {
            IndicatorGroupFamily::VirtualMachines => {
                self.virtual_machines_group.card(row, config, clock)
            }
            IndicatorGroupFamily::VirtualBoxMachines => {
                self.virtualbox_machines_group.card(row, config, clock)
            }
            IndicatorGroupFamily::VmwareMachines => {
                self.vmware_machines_group.card(row, config, clock)
            }
            IndicatorGroupFamily::MicrovmGuests => {
                self.microvm_guests_group.card(row, config, clock)
            }
            IndicatorGroupFamily::IncusInstances => {
                self.incus_instances_group.card(row, config, clock)
            }
            IndicatorGroupFamily::NspawnContainers => {
                self.nspawn_containers_group.card(row, config, clock)
            }
            IndicatorGroupFamily::LxcContainers => {
                self.lxc_containers_group.card(row, config, clock)
            }
            IndicatorGroupFamily::PodmanEngines => {
                self.podman_engines_group.card(row, config, clock)
            }
            IndicatorGroupFamily::DockerEngines => {
                self.docker_engines_group.card(row, config, clock)
            }
            IndicatorGroupFamily::ApptainerContainers => {
                self.apptainer_containers_group.card(row, config, clock)
            }
            IndicatorGroupFamily::WaydroidContainer => {
                self.waydroid_container_group.card(row, config)
            }
            IndicatorGroupFamily::FlatpakSandboxes => {
                self.flatpak_sandboxes_group.card(row, config, clock)
            }
            IndicatorGroupFamily::CgroupMemoryLimits => {
                self.cgroup_memory_limits_group.card(row, config, clock)
            }
            _ => NodeCard::default(),
        }
    }
}
