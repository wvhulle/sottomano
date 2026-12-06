use sottomano_system_readings::disk_storage::disk_io_activity::DiskTransferDirection;

use super::disk_space::DiskSpace;
use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        panel_node::{ErasedIndicator, IndicatorGroup},
    },
    panel_menus::{
        Clock, Config, IndicatorGroupFamily, IndicatorGroupIdentity,
        storage_menu::{
            ErasedNode, PhysicalDriveGroup,
            mount_discovery::MountDiscovery,
            physical_drive_group::{
                DriveInteraction, DriveMessage, DriveSource, KernelDevice, NodeName, PanelNode,
                Phosphor, PhysicalDiskSamples, Weight, disk_group_identity,
                disk_transfer::DiskTransferRate, drive_health::DriveHealthState,
            },
        },
    },
};
pub struct DiskDrive<'model> {
    pub drives: &'model PhysicalDriveGroup,
    pub disk: &'model KernelDevice,
    pub samples: &'model PhysicalDiskSamples,
}

impl<'model> PanelNode<'model> for DiskDrive<'model> {
    type Message = DriveMessage;
    type Interaction = DriveInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        self.drives.disk_group_title(self.disk)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Cylinder(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let drives = self.drives;
        let disk = self.disk;
        let samples = self.samples;
        [ErasedIndicator(DiskSpace {
            drives,
            disk,
            samples,
        })
        .into()]
        .into_iter()
        .chain(
            PhysicalDriveGroup::bcachefs_members(disk, samples)
                .into_iter()
                .map(|member| ErasedIndicator(member).into()),
        )
        .chain([
            ErasedIndicator(DriveHealthState { disk, samples }).into(),
            ErasedIndicator(DiskTransferRate {
                disk,
                samples,
                direction: DiskTransferDirection::Read,
            })
            .into(),
            ErasedIndicator(DiskTransferRate {
                disk,
                samples,
                direction: DiskTransferDirection::Write,
            })
            .into(),
        ])
        .collect()
    }
}

impl<'model> IndicatorGroup<'model> for DiskDrive<'model> {
    type Headline = ErasedIndicator<DiskSpace<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        disk_group_identity(self.disk)
    }

    fn headline(&self) -> ErasedIndicator<DiskSpace<'model>> {
        ErasedIndicator(DiskSpace {
            drives: self.drives,
            disk: self.disk,
            samples: self.samples,
        })
    }
}

pub struct DriveDiscovery<'model> {
    pub drives: &'model PhysicalDriveGroup,
}

impl<'model> DriveDiscovery<'model> {
    fn mount_discovery(&self) -> MountDiscovery<'model> {
        MountDiscovery {
            discovery: &self.drives.discovery,
            refresh: DriveInteraction::Refresh(DriveSource::MountDiscovery).into(),
        }
    }
}

impl<'model> PanelNode<'model> for DriveDiscovery<'model> {
    type Message = DriveMessage;
    type Interaction = DriveInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::PhysicalDrive.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Cylinder(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        vec![ErasedIndicator(self.mount_discovery()).into()]
    }
}

impl<'model> IndicatorGroup<'model> for DriveDiscovery<'model> {
    type Headline = ErasedIndicator<MountDiscovery<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::PhysicalDrive)
    }

    fn headline(&self) -> ErasedIndicator<MountDiscovery<'model>> {
        ErasedIndicator(self.mount_discovery())
    }
}
