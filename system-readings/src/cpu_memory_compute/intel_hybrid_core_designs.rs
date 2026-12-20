use std::collections::HashMap;

use udev::Device;

use super::cpu_topology::{CoreDesign, cpulist};
use crate::system_protocol_clients::udev_device_attributes::DeviceAttributes;

const EVENT_SOURCE_SUBSYSTEM: &str = "event_source";

fn pmu_cpus(pmu_name: &str) -> Option<String> {
    let pmu =
        Device::from_subsystem_sysname(EVENT_SOURCE_SUBSYSTEM.to_owned(), pmu_name.to_owned())
            .inspect_err(|lookup_failure| {
                tracing::debug!(%pmu_name, error = %lookup_failure, "intel hybrid: no such pmu");
            })
            .ok()?;
    pmu.attribute_text("cpus")
}

pub(super) fn read() -> Option<HashMap<u32, CoreDesign>> {
    let performance = pmu_cpus("cpu_core")?;
    let efficient = pmu_cpus("cpu_atom")?;
    Some(core_designs_by_cpu(&performance, &efficient))
}

fn core_designs_by_cpu(performance: &str, efficient: &str) -> HashMap<u32, CoreDesign> {
    let performance = cpulist(performance).map(|cpu| (cpu, CoreDesign::IntelPerformanceCore));
    let efficient = cpulist(efficient).map(|cpu| (cpu, CoreDesign::IntelEfficientCore));
    performance.chain(efficient).collect()
}
