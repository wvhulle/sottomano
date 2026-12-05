use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::DesktopBuses;

use super::{
    VirtualizationMenu,
    apptainer_containers_group::{ApptainerContainersInteraction, ApptainerContainersMessage},
    cgroup_memory_limits_group::{CgroupMemoryLimitsInteraction, CgroupMemoryLimitsMessage},
    docker_engines_group::{DockerEnginesInteraction, DockerEnginesMessage},
    flatpak_sandboxes_group::{FlatpakSandboxesInteraction, FlatpakSandboxesMessage},
    incus_instances_group::{IncusInstancesInteraction, IncusInstancesMessage},
    lxc_containers_group::{LxcContainersInteraction, LxcContainersMessage},
    microvm_guests_group::{MicrovmGuestsInteraction, MicrovmGuestsMessage},
    nspawn_containers_group::{NspawnContainersInteraction, NspawnContainersMessage},
    podman_engines_group::{PodmanEnginesInteraction, PodmanEnginesMessage},
    virtual_machines_group::{
        VirtualMachinesGroup, VirtualMachinesInteraction, VirtualMachinesMessage,
    },
    virtualbox_machines_group::{VirtualBoxMachinesInteraction, VirtualBoxMachinesMessage},
    vmware_machines_group::{VmwareMachinesInteraction, VmwareMachinesMessage},
    waydroid_container_group::{WaydroidContainerInteraction, WaydroidContainerMessage},
};
use crate::{
    group_indicators::indicator_group_interaction::IndicatorGroupInteraction,
    group_menus::group_source_demand::GroupSourceDemand,
    panel_menus::{
        menu_routing::{PanelMenusInteraction, PanelMenusMessage},
        menu_update::MenuUpdate,
    },
};

#[derive(Debug)]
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
    WaydroidContainer(WaydroidContainerMessage),
    FlatpakSandboxes(FlatpakSandboxesMessage),
    CgroupMemoryLimits(CgroupMemoryLimitsMessage),
}

#[derive(Debug, Clone)]
pub enum VirtualizationMenuInteraction {
    VirtualMachines(VirtualMachinesInteraction),
    VirtualBoxMachines(VirtualBoxMachinesInteraction),
    VmwareMachines(VmwareMachinesInteraction),
    MicrovmGuests(MicrovmGuestsInteraction),
    IncusInstances(IncusInstancesInteraction),
    NspawnContainers(NspawnContainersInteraction),
    LxcContainers(LxcContainersInteraction),
    PodmanEngines(PodmanEnginesInteraction),
    DockerEngines(DockerEnginesInteraction),
    ApptainerContainers(ApptainerContainersInteraction),
    WaydroidContainer(WaydroidContainerInteraction),
    FlatpakSandboxes(FlatpakSandboxesInteraction),
    CgroupMemoryLimits(CgroupMemoryLimitsInteraction),
}

impl VirtualizationMenu {
    pub fn update(
        &mut self,
        message: VirtualizationMenuMessage,
        clock: Clock,
    ) -> MenuUpdate<VirtualizationMenuMessage> {
        match message {
            VirtualizationMenuMessage::VirtualMachines(delivery) => self
                .virtual_machines_group
                .update(delivery, clock)
                .map(VirtualizationMenuMessage::VirtualMachines),
            VirtualizationMenuMessage::VirtualBoxMachines(delivery) => {
                MenuUpdate::from(self.virtualbox_machines_group.update(delivery, clock))
                    .map(VirtualizationMenuMessage::VirtualBoxMachines)
            }
            VirtualizationMenuMessage::VmwareMachines(delivery) => {
                MenuUpdate::from(self.vmware_machines_group.update(delivery, clock))
                    .map(VirtualizationMenuMessage::VmwareMachines)
            }
            VirtualizationMenuMessage::MicrovmGuests(delivery) => {
                MenuUpdate::from(self.microvm_guests_group.update(delivery, clock))
                    .map(VirtualizationMenuMessage::MicrovmGuests)
            }
            VirtualizationMenuMessage::IncusInstances(delivery) => {
                MenuUpdate::from(self.incus_instances_group.update(delivery, clock))
                    .map(VirtualizationMenuMessage::IncusInstances)
            }
            VirtualizationMenuMessage::NspawnContainers(delivery) => {
                MenuUpdate::from(self.nspawn_containers_group.update(delivery, clock))
                    .map(VirtualizationMenuMessage::NspawnContainers)
            }
            VirtualizationMenuMessage::LxcContainers(delivery) => {
                MenuUpdate::from(self.lxc_containers_group.update(delivery, clock))
                    .map(VirtualizationMenuMessage::LxcContainers)
            }
            VirtualizationMenuMessage::PodmanEngines(delivery) => {
                MenuUpdate::from(self.podman_engines_group.update(delivery, clock))
                    .map(VirtualizationMenuMessage::PodmanEngines)
            }
            VirtualizationMenuMessage::DockerEngines(delivery) => {
                MenuUpdate::from(self.docker_engines_group.update(delivery, clock))
                    .map(VirtualizationMenuMessage::DockerEngines)
            }
            VirtualizationMenuMessage::ApptainerContainers(delivery) => {
                MenuUpdate::from(self.apptainer_containers_group.update(delivery, clock))
                    .map(VirtualizationMenuMessage::ApptainerContainers)
            }
            VirtualizationMenuMessage::WaydroidContainer(delivery) => {
                MenuUpdate::from(self.waydroid_container_group.update(delivery, clock))
                    .map(VirtualizationMenuMessage::WaydroidContainer)
            }
            VirtualizationMenuMessage::FlatpakSandboxes(delivery) => {
                MenuUpdate::from(self.flatpak_sandboxes_group.update(delivery, clock))
                    .map(VirtualizationMenuMessage::FlatpakSandboxes)
            }
            VirtualizationMenuMessage::CgroupMemoryLimits(delivery) => {
                MenuUpdate::from(self.cgroup_memory_limits_group.update(delivery, clock))
                    .map(VirtualizationMenuMessage::CgroupMemoryLimits)
            }
        }
    }

    pub fn interact(
        &mut self,
        interaction: VirtualizationMenuInteraction,
    ) -> MenuUpdate<VirtualizationMenuMessage> {
        match interaction {
            VirtualizationMenuInteraction::VirtualMachines(interaction) => self
                .virtual_machines_group
                .interact(interaction)
                .map(VirtualizationMenuMessage::VirtualMachines),
            VirtualizationMenuInteraction::VirtualBoxMachines(interaction) => {
                MenuUpdate::from(self.virtualbox_machines_group.interact(interaction))
                    .map(VirtualizationMenuMessage::VirtualBoxMachines)
            }
            VirtualizationMenuInteraction::VmwareMachines(interaction) => {
                MenuUpdate::from(self.vmware_machines_group.interact(interaction))
                    .map(VirtualizationMenuMessage::VmwareMachines)
            }
            VirtualizationMenuInteraction::MicrovmGuests(interaction) => {
                MenuUpdate::from(self.microvm_guests_group.interact(interaction))
                    .map(VirtualizationMenuMessage::MicrovmGuests)
            }
            VirtualizationMenuInteraction::IncusInstances(interaction) => {
                MenuUpdate::from(self.incus_instances_group.interact(interaction))
                    .map(VirtualizationMenuMessage::IncusInstances)
            }
            VirtualizationMenuInteraction::NspawnContainers(interaction) => {
                MenuUpdate::from(self.nspawn_containers_group.interact(interaction))
                    .map(VirtualizationMenuMessage::NspawnContainers)
            }
            VirtualizationMenuInteraction::LxcContainers(interaction) => {
                MenuUpdate::from(self.lxc_containers_group.interact(interaction))
                    .map(VirtualizationMenuMessage::LxcContainers)
            }
            VirtualizationMenuInteraction::PodmanEngines(interaction) => {
                MenuUpdate::from(self.podman_engines_group.interact(interaction))
                    .map(VirtualizationMenuMessage::PodmanEngines)
            }
            VirtualizationMenuInteraction::DockerEngines(interaction) => {
                MenuUpdate::from(self.docker_engines_group.interact(interaction))
                    .map(VirtualizationMenuMessage::DockerEngines)
            }
            VirtualizationMenuInteraction::ApptainerContainers(interaction) => {
                MenuUpdate::from(self.apptainer_containers_group.interact(interaction))
                    .map(VirtualizationMenuMessage::ApptainerContainers)
            }
            VirtualizationMenuInteraction::WaydroidContainer(interaction) => {
                MenuUpdate::from(self.waydroid_container_group.interact(interaction))
                    .map(VirtualizationMenuMessage::WaydroidContainer)
            }
            VirtualizationMenuInteraction::FlatpakSandboxes(interaction) => {
                MenuUpdate::from(self.flatpak_sandboxes_group.interact(interaction))
                    .map(VirtualizationMenuMessage::FlatpakSandboxes)
            }
            VirtualizationMenuInteraction::CgroupMemoryLimits(interaction) => {
                MenuUpdate::from(self.cgroup_memory_limits_group.interact(interaction))
                    .map(VirtualizationMenuMessage::CgroupMemoryLimits)
            }
        }
    }

    pub fn subscription(
        &self,
        source_demand: impl Fn(IndicatorGroupFamily) -> GroupSourceDemand,
    ) -> Subscription<VirtualizationMenuMessage> {
        Subscription::batch([
            self.incus_instances_group
                .subscription(source_demand(IndicatorGroupFamily::IncusInstances))
                .map(VirtualizationMenuMessage::IncusInstances),
            self.lxc_containers_group
                .subscription(source_demand(IndicatorGroupFamily::LxcContainers))
                .map(VirtualizationMenuMessage::LxcContainers),
            self.flatpak_sandboxes_group
                .subscription(source_demand(IndicatorGroupFamily::FlatpakSandboxes))
                .map(VirtualizationMenuMessage::FlatpakSandboxes),
            self.virtualbox_machines_group
                .subscription(source_demand(IndicatorGroupFamily::VirtualBoxMachines))
                .map(VirtualizationMenuMessage::VirtualBoxMachines),
            self.vmware_machines_group
                .subscription(source_demand(IndicatorGroupFamily::VmwareMachines))
                .map(VirtualizationMenuMessage::VmwareMachines),
            self.apptainer_containers_group
                .subscription(source_demand(IndicatorGroupFamily::ApptainerContainers))
                .map(VirtualizationMenuMessage::ApptainerContainers),
            self.docker_engines_group
                .subscription(source_demand(IndicatorGroupFamily::DockerEngines))
                .map(VirtualizationMenuMessage::DockerEngines),
            self.cgroup_memory_limits_group
                .subscription()
                .map(VirtualizationMenuMessage::CgroupMemoryLimits),
        ])
    }

    pub fn bus_subscription(
        &self,
        buses: &DesktopBuses,
        source_demand: impl Fn(IndicatorGroupFamily) -> GroupSourceDemand,
    ) -> Subscription<VirtualizationMenuMessage> {
        Subscription::batch([
            self.podman_engines_group
                .subscription(buses)
                .map(VirtualizationMenuMessage::PodmanEngines),
            VirtualMachinesGroup::subscription(buses)
                .map(VirtualizationMenuMessage::VirtualMachines),
            self.waydroid_container_group
                .subscription(
                    buses,
                    source_demand(IndicatorGroupFamily::WaydroidContainer),
                )
                .map(VirtualizationMenuMessage::WaydroidContainer),
            self.nspawn_containers_group
                .subscription(buses)
                .map(VirtualizationMenuMessage::NspawnContainers),
            self.microvm_guests_group
                .subscription(source_demand(IndicatorGroupFamily::MicrovmGuests), buses)
                .map(VirtualizationMenuMessage::MicrovmGuests),
        ])
    }
}

impl From<VirtualizationMenuInteraction> for IndicatorGroupInteraction {
    fn from(interaction: VirtualizationMenuInteraction) -> Self {
        IndicatorGroupInteraction::from(PanelMenusInteraction::Virtualization(interaction))
    }
}

impl From<VirtualMachinesInteraction> for IndicatorGroupInteraction {
    fn from(interaction: VirtualMachinesInteraction) -> Self {
        IndicatorGroupInteraction::from(VirtualizationMenuInteraction::VirtualMachines(interaction))
    }
}

impl From<VirtualBoxMachinesInteraction> for IndicatorGroupInteraction {
    fn from(interaction: VirtualBoxMachinesInteraction) -> Self {
        IndicatorGroupInteraction::from(VirtualizationMenuInteraction::VirtualBoxMachines(
            interaction,
        ))
    }
}

impl From<VmwareMachinesInteraction> for IndicatorGroupInteraction {
    fn from(interaction: VmwareMachinesInteraction) -> Self {
        IndicatorGroupInteraction::from(VirtualizationMenuInteraction::VmwareMachines(interaction))
    }
}

impl From<MicrovmGuestsInteraction> for IndicatorGroupInteraction {
    fn from(interaction: MicrovmGuestsInteraction) -> Self {
        IndicatorGroupInteraction::from(VirtualizationMenuInteraction::MicrovmGuests(interaction))
    }
}

impl From<IncusInstancesInteraction> for IndicatorGroupInteraction {
    fn from(interaction: IncusInstancesInteraction) -> Self {
        IndicatorGroupInteraction::from(VirtualizationMenuInteraction::IncusInstances(interaction))
    }
}

impl From<NspawnContainersInteraction> for IndicatorGroupInteraction {
    fn from(interaction: NspawnContainersInteraction) -> Self {
        IndicatorGroupInteraction::from(VirtualizationMenuInteraction::NspawnContainers(
            interaction,
        ))
    }
}

impl From<LxcContainersInteraction> for IndicatorGroupInteraction {
    fn from(interaction: LxcContainersInteraction) -> Self {
        IndicatorGroupInteraction::from(VirtualizationMenuInteraction::LxcContainers(interaction))
    }
}

impl From<ApptainerContainersInteraction> for IndicatorGroupInteraction {
    fn from(interaction: ApptainerContainersInteraction) -> Self {
        IndicatorGroupInteraction::from(VirtualizationMenuInteraction::ApptainerContainers(
            interaction,
        ))
    }
}

impl From<WaydroidContainerInteraction> for IndicatorGroupInteraction {
    fn from(interaction: WaydroidContainerInteraction) -> Self {
        IndicatorGroupInteraction::from(VirtualizationMenuInteraction::WaydroidContainer(
            interaction,
        ))
    }
}

impl From<FlatpakSandboxesInteraction> for IndicatorGroupInteraction {
    fn from(interaction: FlatpakSandboxesInteraction) -> Self {
        IndicatorGroupInteraction::from(VirtualizationMenuInteraction::FlatpakSandboxes(
            interaction,
        ))
    }
}

impl From<CgroupMemoryLimitsInteraction> for IndicatorGroupInteraction {
    fn from(interaction: CgroupMemoryLimitsInteraction) -> Self {
        IndicatorGroupInteraction::from(VirtualizationMenuInteraction::CgroupMemoryLimits(
            interaction,
        ))
    }
}

impl From<VirtualMachinesMessage> for PanelMenusMessage {
    fn from(message: VirtualMachinesMessage) -> Self {
        PanelMenusMessage::Virtualization(VirtualizationMenuMessage::VirtualMachines(message))
    }
}

impl From<VirtualBoxMachinesMessage> for PanelMenusMessage {
    fn from(message: VirtualBoxMachinesMessage) -> Self {
        PanelMenusMessage::Virtualization(VirtualizationMenuMessage::VirtualBoxMachines(message))
    }
}

impl From<VmwareMachinesMessage> for PanelMenusMessage {
    fn from(message: VmwareMachinesMessage) -> Self {
        PanelMenusMessage::Virtualization(VirtualizationMenuMessage::VmwareMachines(message))
    }
}

impl From<MicrovmGuestsMessage> for PanelMenusMessage {
    fn from(message: MicrovmGuestsMessage) -> Self {
        PanelMenusMessage::Virtualization(VirtualizationMenuMessage::MicrovmGuests(message))
    }
}

impl From<IncusInstancesMessage> for PanelMenusMessage {
    fn from(message: IncusInstancesMessage) -> Self {
        PanelMenusMessage::Virtualization(VirtualizationMenuMessage::IncusInstances(message))
    }
}

impl From<NspawnContainersMessage> for PanelMenusMessage {
    fn from(message: NspawnContainersMessage) -> Self {
        PanelMenusMessage::Virtualization(VirtualizationMenuMessage::NspawnContainers(message))
    }
}

impl From<LxcContainersMessage> for PanelMenusMessage {
    fn from(message: LxcContainersMessage) -> Self {
        PanelMenusMessage::Virtualization(VirtualizationMenuMessage::LxcContainers(message))
    }
}

impl From<PodmanEnginesMessage> for PanelMenusMessage {
    fn from(message: PodmanEnginesMessage) -> Self {
        PanelMenusMessage::Virtualization(VirtualizationMenuMessage::PodmanEngines(message))
    }
}

impl From<DockerEnginesMessage> for PanelMenusMessage {
    fn from(message: DockerEnginesMessage) -> Self {
        PanelMenusMessage::Virtualization(VirtualizationMenuMessage::DockerEngines(message))
    }
}

impl From<ApptainerContainersMessage> for PanelMenusMessage {
    fn from(message: ApptainerContainersMessage) -> Self {
        PanelMenusMessage::Virtualization(VirtualizationMenuMessage::ApptainerContainers(message))
    }
}

impl From<WaydroidContainerMessage> for PanelMenusMessage {
    fn from(message: WaydroidContainerMessage) -> Self {
        PanelMenusMessage::Virtualization(VirtualizationMenuMessage::WaydroidContainer(message))
    }
}

impl From<FlatpakSandboxesMessage> for PanelMenusMessage {
    fn from(message: FlatpakSandboxesMessage) -> Self {
        PanelMenusMessage::Virtualization(VirtualizationMenuMessage::FlatpakSandboxes(message))
    }
}

impl From<CgroupMemoryLimitsMessage> for PanelMenusMessage {
    fn from(message: CgroupMemoryLimitsMessage) -> Self {
        PanelMenusMessage::Virtualization(VirtualizationMenuMessage::CgroupMemoryLimits(message))
    }
}
