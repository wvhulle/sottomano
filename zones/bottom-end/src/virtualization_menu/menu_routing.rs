use std::iter;

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode,
};
use sottomano_surfaces::{background_runtime::clock::Clock, menu_handles::node_key::NodeKey};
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
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, VirtualizationMenuMessage> {
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => {
                Column::with_children(self.group_views(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                ))
                .into()
            }
            DrawPlacement::PanelItem => {
                Row::with_children(self.group_views(config, clock, placement)).into()
            }
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: VirtualizationMenuMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<VirtualizationMenuMessage> {
        match message {
            VirtualizationMenuMessage::VirtualMachines(message) => self
                .virtual_machines_group
                .update(message, config, clock, ())
                .map(VirtualizationMenuMessage::VirtualMachines),
            VirtualizationMenuMessage::VirtualBoxMachines(message) => self
                .virtualbox_machines_group
                .update(message, config, clock, ())
                .map(VirtualizationMenuMessage::VirtualBoxMachines),
            VirtualizationMenuMessage::VmwareMachines(message) => self
                .vmware_machines_group
                .update(message, config, clock, ())
                .map(VirtualizationMenuMessage::VmwareMachines),
            VirtualizationMenuMessage::MicrovmGuests(message) => self
                .microvm_guests_group
                .update(message, config, clock, ())
                .map(VirtualizationMenuMessage::MicrovmGuests),
            VirtualizationMenuMessage::IncusInstances(message) => self
                .incus_instances_group
                .update(message, config, clock, ())
                .map(VirtualizationMenuMessage::IncusInstances),
            VirtualizationMenuMessage::NspawnContainers(message) => self
                .nspawn_containers_group
                .update(message, config, clock, ())
                .map(VirtualizationMenuMessage::NspawnContainers),
            VirtualizationMenuMessage::LxcContainers(message) => self
                .lxc_containers_group
                .update(message, config, clock, ())
                .map(VirtualizationMenuMessage::LxcContainers),
            VirtualizationMenuMessage::PodmanEngines(message) => self
                .podman_engines_group
                .update(message, config, clock, ())
                .map(VirtualizationMenuMessage::PodmanEngines),
            VirtualizationMenuMessage::DockerEngines(message) => self
                .docker_engines_group
                .update(message, config, clock, ())
                .map(VirtualizationMenuMessage::DockerEngines),
            VirtualizationMenuMessage::ApptainerContainers(message) => self
                .apptainer_containers_group
                .update(message, config, clock, ())
                .map(VirtualizationMenuMessage::ApptainerContainers),
            VirtualizationMenuMessage::WaydroidContainer(message) => self
                .waydroid_container_group
                .update(message, config, clock, ())
                .map(VirtualizationMenuMessage::WaydroidContainer),
            VirtualizationMenuMessage::FlatpakSandboxes(message) => self
                .flatpak_sandboxes_group
                .update(message, config, clock, ())
                .map(VirtualizationMenuMessage::FlatpakSandboxes),
            VirtualizationMenuMessage::CgroupMemoryLimits(message) => self
                .cgroup_memory_limits_group
                .update(message, config, clock, ())
                .map(VirtualizationMenuMessage::CgroupMemoryLimits),
            VirtualizationMenuMessage::Shared(shared) => NodeAction::Batch(
                [
                    VirtualizationMenuMessage::VirtualMachines(VirtualMachinesMessage::State(
                        shared.clone(),
                    )),
                    VirtualizationMenuMessage::VirtualBoxMachines(
                        VirtualBoxMachinesMessage::State(shared.clone()),
                    ),
                    VirtualizationMenuMessage::VmwareMachines(VmwareMachinesMessage::State(
                        shared.clone(),
                    )),
                    VirtualizationMenuMessage::MicrovmGuests(MicrovmGuestsMessage::State(
                        shared.clone(),
                    )),
                    VirtualizationMenuMessage::IncusInstances(IncusInstancesMessage::State(
                        shared.clone(),
                    )),
                    VirtualizationMenuMessage::NspawnContainers(NspawnContainersMessage::State(
                        shared.clone(),
                    )),
                    VirtualizationMenuMessage::LxcContainers(LxcContainersMessage::State(
                        shared.clone(),
                    )),
                    VirtualizationMenuMessage::PodmanEngines(PodmanEnginesMessage::State(
                        shared.clone(),
                    )),
                    VirtualizationMenuMessage::DockerEngines(DockerEnginesMessage::State(
                        shared.clone(),
                    )),
                    VirtualizationMenuMessage::ApptainerContainers(
                        ApptainerContainersMessage::State(shared.clone()),
                    ),
                    VirtualizationMenuMessage::WaydroidContainer(WaydroidGroupMessage::State(
                        shared.clone(),
                    )),
                    VirtualizationMenuMessage::FlatpakSandboxes(FlatpakSandboxesMessage::State(
                        shared.clone(),
                    )),
                    VirtualizationMenuMessage::CgroupMemoryLimits(
                        CgroupMemoryLimitsMessage::State(shared),
                    ),
                ]
                .into_iter()
                .map(|restore| self.update(restore, config, clock, ()))
                .collect(),
            ),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<VirtualizationMenuMessage> {
        Subscription::batch([
            self.virtual_machines_group
                .subscription(config, ())
                .map(VirtualizationMenuMessage::VirtualMachines),
            self.virtualbox_machines_group
                .subscription(config, ())
                .map(VirtualizationMenuMessage::VirtualBoxMachines),
            self.vmware_machines_group
                .subscription(config, ())
                .map(VirtualizationMenuMessage::VmwareMachines),
            self.microvm_guests_group
                .subscription(config, ())
                .map(VirtualizationMenuMessage::MicrovmGuests),
            self.incus_instances_group
                .subscription(config, ())
                .map(VirtualizationMenuMessage::IncusInstances),
            self.nspawn_containers_group
                .subscription(config, ())
                .map(VirtualizationMenuMessage::NspawnContainers),
            self.lxc_containers_group
                .subscription(config, ())
                .map(VirtualizationMenuMessage::LxcContainers),
            self.podman_engines_group
                .subscription(config, ())
                .map(VirtualizationMenuMessage::PodmanEngines),
            self.docker_engines_group
                .subscription(config, ())
                .map(VirtualizationMenuMessage::DockerEngines),
            self.apptainer_containers_group
                .subscription(config, ())
                .map(VirtualizationMenuMessage::ApptainerContainers),
            self.waydroid_container_group
                .subscription(config, ())
                .map(VirtualizationMenuMessage::WaydroidContainer),
            self.flatpak_sandboxes_group
                .subscription(config, ())
                .map(VirtualizationMenuMessage::FlatpakSandboxes),
            self.cgroup_memory_limits_group
                .subscription(config, ())
                .map(VirtualizationMenuMessage::CgroupMemoryLimits),
        ])
    }
}

impl VirtualizationMenu {
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, VirtualizationMenuMessage>> {
        iter::once(
            CascadeGroup::with_rows_when_open(
                self.virtual_machines_group.state.key.clone(),
                self.virtual_machines_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || self.virtual_machines_group.rows_view(config, clock, layout),
            )
            .map(VirtualizationMenuMessage::VirtualMachines),
        )
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.virtualbox_machines_group.state.key.clone(),
                self.virtualbox_machines_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || {
                    self.virtualbox_machines_group
                        .rows_view(config, clock, layout)
                },
            )
            .map(VirtualizationMenuMessage::VirtualBoxMachines),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.vmware_machines_group.state.key.clone(),
                self.vmware_machines_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || self.vmware_machines_group.rows_view(config, clock, layout),
            )
            .map(VirtualizationMenuMessage::VmwareMachines),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.microvm_guests_group.state.key.clone(),
                self.microvm_guests_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || self.microvm_guests_group.rows_view(config, clock, layout),
            )
            .map(VirtualizationMenuMessage::MicrovmGuests),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.incus_instances_group.state.key.clone(),
                self.incus_instances_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || self.incus_instances_group.rows_view(config, clock, layout),
            )
            .map(VirtualizationMenuMessage::IncusInstances),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.nspawn_containers_group.state.key.clone(),
                self.nspawn_containers_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || {
                    self.nspawn_containers_group
                        .rows_view(config, clock, layout)
                },
            )
            .map(VirtualizationMenuMessage::NspawnContainers),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.lxc_containers_group.state.key.clone(),
                self.lxc_containers_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || self.lxc_containers_group.rows_view(config, clock, layout),
            )
            .map(VirtualizationMenuMessage::LxcContainers),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.podman_engines_group.state.key.clone(),
                self.podman_engines_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || self.podman_engines_group.rows_view(config, clock, layout),
            )
            .map(VirtualizationMenuMessage::PodmanEngines),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.docker_engines_group.state.key.clone(),
                self.docker_engines_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || self.docker_engines_group.rows_view(config, clock, layout),
            )
            .map(VirtualizationMenuMessage::DockerEngines),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.apptainer_containers_group.state.key.clone(),
                self.apptainer_containers_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || {
                    self.apptainer_containers_group
                        .rows_view(config, clock, layout)
                },
            )
            .map(VirtualizationMenuMessage::ApptainerContainers),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.waydroid_container_group.state.key.clone(),
                self.waydroid_container_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || {
                    self.waydroid_container_group
                        .rows_view(config, clock, layout)
                },
            )
            .map(VirtualizationMenuMessage::WaydroidContainer),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.flatpak_sandboxes_group.state.key.clone(),
                self.flatpak_sandboxes_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || {
                    self.flatpak_sandboxes_group
                        .rows_view(config, clock, layout)
                },
            )
            .map(VirtualizationMenuMessage::FlatpakSandboxes),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.cgroup_memory_limits_group.state.key.clone(),
                self.cgroup_memory_limits_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || {
                    self.cgroup_memory_limits_group
                        .rows_view(config, clock, layout)
                },
            )
            .map(VirtualizationMenuMessage::CgroupMemoryLimits),
        ))
        .collect()
    }
}
