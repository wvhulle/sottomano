use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_panel_nodes::group_indicators::node_tree::{MenuGroup, panel_node::PanelNode};
use sottomano_surfaces::menu_handles::{
    menu_group_keys::VirtualizationGroupKey, menu_labels::MenuLabel,
    zone_menu_keys::BottomEndMenuKey,
};

pub mod apptainer_containers_group;
pub mod cgroup_memory_limits_group;
pub mod container_family_group;
pub mod docker_engines_group;
pub mod engine_container_indicator;
pub mod engine_containers;
pub mod flatpak_sandboxes_group;
pub mod guest_power;
pub mod guest_switches;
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
    lxc_containers_group::LxcContainersGroup, menu_routing::VirtualizationMenuMessage,
    microvm_guests_group::MicrovmGuestsGroup, nspawn_containers_group::NspawnContainersGroup,
    podman_engines_group::PodmanEnginesGroup, virtual_machines_group::VirtualMachinesGroup,
    virtualbox_machines_group::VirtualBoxMachinesGroup, vmware_machines_group::VmwareMachinesGroup,
    waydroid_container_group::WaydroidContainerGroup,
};

pub struct VirtualizationMenu {
    pub groups: BTreeMap<VirtualizationGroupKey, Box<dyn MenuGroup<VirtualizationMenu>>>,
}

impl Default for VirtualizationMenu {
    fn default() -> Self {
        let groups: [(
            VirtualizationGroupKey,
            Box<dyn MenuGroup<VirtualizationMenu>>,
        ); 13] = [
            (
                VirtualizationGroupKey::VirtualMachines,
                Box::new(VirtualMachinesGroup::default()),
            ),
            (
                VirtualizationGroupKey::VirtualBoxMachines,
                Box::new(VirtualBoxMachinesGroup::default()),
            ),
            (
                VirtualizationGroupKey::VmwareMachines,
                Box::new(VmwareMachinesGroup::default()),
            ),
            (
                VirtualizationGroupKey::MicrovmGuests,
                Box::new(MicrovmGuestsGroup::default()),
            ),
            (
                VirtualizationGroupKey::IncusInstances,
                Box::new(IncusInstancesGroup::default()),
            ),
            (
                VirtualizationGroupKey::NspawnContainers,
                Box::new(NspawnContainersGroup::default()),
            ),
            (
                VirtualizationGroupKey::LxcContainers,
                Box::new(LxcContainersGroup::default()),
            ),
            (
                VirtualizationGroupKey::PodmanEngines,
                Box::new(PodmanEnginesGroup::default()),
            ),
            (
                VirtualizationGroupKey::DockerEngines,
                Box::new(DockerEnginesGroup::default()),
            ),
            (
                VirtualizationGroupKey::ApptainerContainers,
                Box::new(ApptainerContainersGroup::default()),
            ),
            (
                VirtualizationGroupKey::WaydroidContainer,
                Box::new(WaydroidContainerGroup::default()),
            ),
            (
                VirtualizationGroupKey::FlatpakSandboxes,
                Box::new(FlatpakSandboxesGroup::default()),
            ),
            (
                VirtualizationGroupKey::CgroupMemoryLimits,
                Box::new(CgroupMemoryLimitsGroup::default()),
            ),
        ];
        Self {
            groups: BTreeMap::from(groups),
        }
    }
}

impl Index<VirtualizationGroupKey> for VirtualizationMenu {
    type Output = dyn MenuGroup<VirtualizationMenu>;

    fn index(&self, key: VirtualizationGroupKey) -> &Self::Output {
        self.groups[&key].as_ref()
    }
}

impl Display for VirtualizationMenu {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(MenuLabel::from(BottomEndMenuKey::Virtualization).title)
    }
}

impl PanelNode for VirtualizationMenu {
    type ChildKey = VirtualizationGroupKey;
    type Child = dyn MenuGroup<VirtualizationMenu>;
    type ChildMessage = VirtualizationMenuMessage;
    type ChildInput<'parent> = ();
    type Message = VirtualizationMenuMessage;

    fn child_keys(&self) -> impl Iterator<Item = VirtualizationGroupKey> {
        self.groups.keys().copied()
    }
}
