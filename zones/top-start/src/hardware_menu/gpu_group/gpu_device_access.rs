use sottomano_panel_nodes::group_indicators::{
    node_tree::NodeValue, snapshot_absence::AbsenceCause, subscribed_snapshot::SubscribedSnapshot,
};
use sottomano_surfaces::hover_cards::hover_card_body::{Section, SectionBody};
use sottomano_system_readings::{
    SnapshotSource,
    cpu_memory_compute::pci_gpu_samples::{
        GpuClockSpeed, GpuHandle, GpuMemory, GpuModel, GpuPowerDraw, GpuPowerReading,
        GpuRuntimePower, GpuSnapshot, GpuTemperatureReading,
    },
};

use super::{gpu_clock_speed::GpuClockLabel, gpu_temperature::GpuTemperatureLabel};

pub enum GpuDeviceAccess {
    Readable {
        handle: GpuHandle,
        snapshot: SubscribedSnapshot<GpuSnapshot>,
    },
    Unreadable {
        handle_failure: AbsenceCause<GpuSnapshot>,
    },
}

pub struct GpuDevice {
    pub model: GpuModel,
    pub access: GpuDeviceAccess,
    pub runtime_power: GpuRuntimePower,
}

impl GpuDevice {
    pub fn readable_handle(&self) -> Option<&GpuHandle> {
        match &self.access {
            GpuDeviceAccess::Readable { handle, .. } => Some(handle),
            GpuDeviceAccess::Unreadable { .. } => None,
        }
    }

    pub fn snapshot_value(&self) -> NodeValue<'_, GpuSnapshot> {
        match &self.access {
            GpuDeviceAccess::Readable { snapshot, .. } => NodeValue::from(snapshot),
            GpuDeviceAccess::Unreadable { handle_failure } => NodeValue::from(handle_failure),
        }
    }

    pub fn latest_snapshot(&self) -> Option<&GpuSnapshot> {
        match &self.access {
            GpuDeviceAccess::Readable { snapshot, .. } => snapshot.get(),
            GpuDeviceAccess::Unreadable { .. } => None,
        }
    }

    pub fn snapshot_section(&self, describe: impl FnOnce(&GpuSnapshot) -> SectionBody) -> Section {
        match &self.access {
            GpuDeviceAccess::Readable { snapshot, .. } => snapshot.section(describe),
            GpuDeviceAccess::Unreadable { handle_failure } => {
                handle_failure.source_state(GpuSnapshot::NAME)
            }
        }
    }

    pub fn clock_label(&self) -> Option<GpuClockLabel> {
        let GpuClockSpeed::Reported(current) = self.latest_snapshot()?.graphics_clock else {
            return None;
        };
        Some(GpuClockLabel { current })
    }

    pub fn memory(&self) -> Option<GpuMemory> {
        Some(self.latest_snapshot()?.memory.clone())
    }

    pub fn temperature_label(&self) -> Option<GpuTemperatureLabel> {
        let GpuTemperatureReading::Measured(current) = self.latest_snapshot()?.temperature else {
            return None;
        };
        Some(GpuTemperatureLabel {
            current,
            limits: self.model.temperature_limits,
        })
    }

    pub fn power_label(&self) -> Option<GpuPowerDraw> {
        let GpuPowerReading::Drawing(draw) = self.latest_snapshot()?.power_draw else {
            return None;
        };
        Some(GpuPowerDraw {
            draw,
            limit: self.model.power_limit,
        })
    }
}
