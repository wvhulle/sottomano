use serde::{Deserialize, Serialize};

use super::{IndicatorPath, PlacedChild};
use crate::{
    indicator_keys::{
        child_identity::ChildIdentity, guest_indicators::GuestName,
        waydroid_indicators::WaydroidKey,
    },
    menu_handles::menu_group_keys::VirtualizationGroupKey,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VirtualizationIndicatorPath {
    VirtualMachines(GuestName),
    VirtualBoxMachines(GuestName),
    VmwareMachines(GuestName),
    MicrovmGuests(GuestName),
    IncusInstances(GuestName),
    NspawnContainers(GuestName),
    LxcContainers(GuestName),
    PodmanEngines(GuestName),
    DockerEngines(GuestName),
    ApptainerContainers(GuestName),
    WaydroidContainer(WaydroidKey),
    FlatpakSandboxes(GuestName),
    CgroupMemoryLimits(GuestName),
}

impl From<&VirtualizationIndicatorPath> for VirtualizationGroupKey {
    fn from(path: &VirtualizationIndicatorPath) -> Self {
        match path {
            VirtualizationIndicatorPath::VirtualMachines(_) => {
                VirtualizationGroupKey::VirtualMachines
            }
            VirtualizationIndicatorPath::VirtualBoxMachines(_) => {
                VirtualizationGroupKey::VirtualBoxMachines
            }
            VirtualizationIndicatorPath::VmwareMachines(_) => {
                VirtualizationGroupKey::VmwareMachines
            }
            VirtualizationIndicatorPath::MicrovmGuests(_) => VirtualizationGroupKey::MicrovmGuests,
            VirtualizationIndicatorPath::IncusInstances(_) => {
                VirtualizationGroupKey::IncusInstances
            }
            VirtualizationIndicatorPath::NspawnContainers(_) => {
                VirtualizationGroupKey::NspawnContainers
            }
            VirtualizationIndicatorPath::LxcContainers(_) => VirtualizationGroupKey::LxcContainers,
            VirtualizationIndicatorPath::PodmanEngines(_) => VirtualizationGroupKey::PodmanEngines,
            VirtualizationIndicatorPath::DockerEngines(_) => VirtualizationGroupKey::DockerEngines,
            VirtualizationIndicatorPath::ApptainerContainers(_) => {
                VirtualizationGroupKey::ApptainerContainers
            }
            VirtualizationIndicatorPath::WaydroidContainer(_) => {
                VirtualizationGroupKey::WaydroidContainer
            }
            VirtualizationIndicatorPath::FlatpakSandboxes(_) => {
                VirtualizationGroupKey::FlatpakSandboxes
            }
            VirtualizationIndicatorPath::CgroupMemoryLimits(_) => {
                VirtualizationGroupKey::CgroupMemoryLimits
            }
        }
    }
}

impl<'path> From<&'path VirtualizationIndicatorPath> for &'path dyn ChildIdentity {
    fn from(path: &'path VirtualizationIndicatorPath) -> Self {
        match path {
            VirtualizationIndicatorPath::VirtualMachines(child)
            | VirtualizationIndicatorPath::VirtualBoxMachines(child)
            | VirtualizationIndicatorPath::VmwareMachines(child)
            | VirtualizationIndicatorPath::MicrovmGuests(child)
            | VirtualizationIndicatorPath::IncusInstances(child)
            | VirtualizationIndicatorPath::NspawnContainers(child)
            | VirtualizationIndicatorPath::LxcContainers(child)
            | VirtualizationIndicatorPath::PodmanEngines(child)
            | VirtualizationIndicatorPath::DockerEngines(child)
            | VirtualizationIndicatorPath::ApptainerContainers(child)
            | VirtualizationIndicatorPath::FlatpakSandboxes(child)
            | VirtualizationIndicatorPath::CgroupMemoryLimits(child) => child,
            VirtualizationIndicatorPath::WaydroidContainer(child) => child,
        }
    }
}

impl From<PlacedChild<VirtualizationGroupKey, GuestName>> for IndicatorPath {
    fn from(placed: PlacedChild<VirtualizationGroupKey, GuestName>) -> Self {
        IndicatorPath::Virtualization(match placed.group {
            VirtualizationGroupKey::VirtualMachines => {
                VirtualizationIndicatorPath::VirtualMachines(placed.child)
            }
            VirtualizationGroupKey::VirtualBoxMachines => {
                VirtualizationIndicatorPath::VirtualBoxMachines(placed.child)
            }
            VirtualizationGroupKey::VmwareMachines => {
                VirtualizationIndicatorPath::VmwareMachines(placed.child)
            }
            VirtualizationGroupKey::MicrovmGuests => {
                VirtualizationIndicatorPath::MicrovmGuests(placed.child)
            }
            VirtualizationGroupKey::IncusInstances => {
                VirtualizationIndicatorPath::IncusInstances(placed.child)
            }
            VirtualizationGroupKey::NspawnContainers => {
                VirtualizationIndicatorPath::NspawnContainers(placed.child)
            }
            VirtualizationGroupKey::LxcContainers => {
                VirtualizationIndicatorPath::LxcContainers(placed.child)
            }
            VirtualizationGroupKey::PodmanEngines => {
                VirtualizationIndicatorPath::PodmanEngines(placed.child)
            }
            VirtualizationGroupKey::DockerEngines => {
                VirtualizationIndicatorPath::DockerEngines(placed.child)
            }
            VirtualizationGroupKey::ApptainerContainers => {
                VirtualizationIndicatorPath::ApptainerContainers(placed.child)
            }
            VirtualizationGroupKey::FlatpakSandboxes => {
                VirtualizationIndicatorPath::FlatpakSandboxes(placed.child)
            }
            VirtualizationGroupKey::CgroupMemoryLimits => {
                VirtualizationIndicatorPath::CgroupMemoryLimits(placed.child)
            }
            VirtualizationGroupKey::WaydroidContainer => {
                unreachable!("these indicators belong to another group")
            }
        })
    }
}

impl From<PlacedChild<VirtualizationGroupKey, WaydroidKey>> for IndicatorPath {
    fn from(placed: PlacedChild<VirtualizationGroupKey, WaydroidKey>) -> Self {
        IndicatorPath::Virtualization(VirtualizationIndicatorPath::WaydroidContainer(placed.child))
    }
}
