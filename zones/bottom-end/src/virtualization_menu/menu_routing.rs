use sottomano_panel_nodes::group_indicators::node_tree::{
    MenuNode, NodeAction, NodeStateMessage, change_groups,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, menu_handles::menu_group_keys::VirtualizationGroupKey,
};
use sottomano_toml_config::Config;

use super::{
    VirtualizationMenu, apptainer_containers_group::ApptainerContainersMessage,
    cgroup_memory_limits_group::CgroupMemoryLimitsMessage,
    docker_engines_group::DockerEnginesMessage, flatpak_sandboxes_group::FlatpakSandboxesMessage,
    incus_instances_group::IncusInstancesMessage, lxc_containers_group::LxcContainersMessage,
    microvm_guests_group::MicrovmGuestsMessage, nspawn_containers_group::NspawnContainersMessage,
    podman_engines_group::PodmanEnginesMessage, virtual_machines_group::VirtualMachinesMessage,
    virtualbox_machines_group::VirtualBoxMachinesMessage,
    vmware_machines_group::VmwareMachinesMessage, waydroid_container_group::WaydroidGroupMessage,
};
use crate::{BottomEndZone, session_menu::SessionParentState};

#[derive(Debug, Clone)]
pub enum VirtualizationMenuMessage {
    VirtualMachines(VirtualMachinesMessage),
    VirtualBoxMachines(VirtualBoxMachinesMessage),
    VmwareMachines(VmwareMachinesMessage),
    MicrovmGuests(MicrovmGuestsMessage),
    IncusInstances(IncusInstancesMessage),
    NspawnContainers(NspawnContainersMessage),
    LxcContainers(LxcContainersMessage),
    PodmanEngines(PodmanEnginesMessage),
    DockerEngines(DockerEnginesMessage),
    ApptainerContainers(ApptainerContainersMessage),
    WaydroidContainer(WaydroidGroupMessage),
    FlatpakSandboxes(FlatpakSandboxesMessage),
    CgroupMemoryLimits(CgroupMemoryLimitsMessage),
    Shared(NodeStateMessage),
}

impl MenuNode for VirtualizationMenu {
    type Zone = BottomEndZone;

    fn child_input<'node>(
        &'node self,
        _parent_state: SessionParentState<'node>,
        _config: &'node Config,
    ) -> Self::ChildInput<'node> {
    }

    fn update(
        &mut self,
        message: VirtualizationMenuMessage,
        _parent_state: SessionParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<VirtualizationMenuMessage> {
        let group_key = match &message {
            VirtualizationMenuMessage::VirtualMachines(_) => {
                VirtualizationGroupKey::VirtualMachines
            }
            VirtualizationMenuMessage::VirtualBoxMachines(_) => {
                VirtualizationGroupKey::VirtualBoxMachines
            }
            VirtualizationMenuMessage::VmwareMachines(_) => VirtualizationGroupKey::VmwareMachines,
            VirtualizationMenuMessage::MicrovmGuests(_) => VirtualizationGroupKey::MicrovmGuests,
            VirtualizationMenuMessage::IncusInstances(_) => VirtualizationGroupKey::IncusInstances,
            VirtualizationMenuMessage::NspawnContainers(_) => {
                VirtualizationGroupKey::NspawnContainers
            }
            VirtualizationMenuMessage::LxcContainers(_) => VirtualizationGroupKey::LxcContainers,
            VirtualizationMenuMessage::PodmanEngines(_) => VirtualizationGroupKey::PodmanEngines,
            VirtualizationMenuMessage::DockerEngines(_) => VirtualizationGroupKey::DockerEngines,
            VirtualizationMenuMessage::ApptainerContainers(_) => {
                VirtualizationGroupKey::ApptainerContainers
            }
            VirtualizationMenuMessage::WaydroidContainer(_) => {
                VirtualizationGroupKey::WaydroidContainer
            }
            VirtualizationMenuMessage::FlatpakSandboxes(_) => {
                VirtualizationGroupKey::FlatpakSandboxes
            }
            VirtualizationMenuMessage::CgroupMemoryLimits(_) => {
                VirtualizationGroupKey::CgroupMemoryLimits
            }
            VirtualizationMenuMessage::Shared(shared) => {
                return change_groups(&mut self.groups, |key, group| {
                    group.state_changed(key, shared.clone(), (), config, clock)
                });
            }
        };
        match self.groups.get_mut(&group_key) {
            Some(group) => group.update(group_key, message, (), config, clock),
            None => NodeAction::None,
        }
    }
}
