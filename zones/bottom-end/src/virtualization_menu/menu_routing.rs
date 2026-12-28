use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode, change_groups,
    panel_node::PanelNode as IndexedNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    menu_handles::{menu_group_keys::VirtualizationGroupKey, node_key::NodeKey},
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

impl PanelNode for VirtualizationMenu {
    type Message = VirtualizationMenuMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        (): (),
        (): (),
    ) -> Element<'node, VirtualizationMenuMessage> {
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => {
                Column::with_children(self.group_views(
                    (),
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                ))
                .into()
            }
            DrawPlacement::PanelItem => {
                Row::with_children(self.group_views((), config, clock, DrawPlacement::PanelItem))
                    .align_y(Alignment::Center)
                    .into()
            }
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: VirtualizationMenuMessage,
        config: &Config,
        clock: Clock,
        (): (),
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

    fn subscription(&self, config: &Config, (): ()) -> Subscription<VirtualizationMenuMessage> {
        self.group_subscriptions((), config)
    }
}

impl VirtualizationMenu {
    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> Option<HoverCard> {
        match self.group_card(key, (), config, clock) {
            CardOffer::Card(hover_card) => Some(hover_card),
            CardOffer::NoCard => None,
        }
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, VirtualizationMenuMessage>> {
        self.group_cascades((), config, clock, layout, open_submenus)
    }
}
