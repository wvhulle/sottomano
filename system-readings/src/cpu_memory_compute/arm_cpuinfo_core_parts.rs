use std::collections::HashMap;

use procfs::{CpuInfo, Current};

use super::{CPU_FREQ, cpu_topology::CoreDesign};
use crate::system_protocol_clients::sysfs_attribute_reads::read_trimmed;

pub(super) fn read() -> Option<HashMap<u32, CoreDesign>> {
    let cpuinfo = CpuInfo::current()
        .inspect_err(|cpuinfo_failure| {
            tracing::warn!(error = %cpuinfo_failure, "arm core parts: cannot read cpuinfo");
        })
        .ok()?;
    Some(
        (0..cpuinfo.num_cores())
            .filter_map(|position| cpuinfo.get_info(position))
            .filter_map(|core_fields| {
                let processor_text = core_fields.get("processor")?;
                Some(CorePart {
                    core: processor_text
                        .parse()
                        .inspect_err(|parse_failure| {
                            tracing::warn!(?processor_text, error = %parse_failure, "arm core parts: invalid processor number");
                        })
                        .ok()?,
                    part: (*core_fields.get("CPU part")?).to_owned(),
                })
            })
            .filter_map(|core_part| Some((core_part.core, core_part.design_with_capacity()?)))
            .collect(),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CorePart {
    core: u32,
    part: String,
}

impl CorePart {
    fn design_with_capacity(&self) -> Option<CoreDesign> {
        let capacity = read_trimmed(format!("{CPU_FREQ}/cpu{}/cpu_capacity", self.core))?;
        Some(CoreDesign::ArmCorePart {
            part: self.part.clone(),
            capacity: capacity
                .parse()
                .inspect_err(|parse_failure| {
                    tracing::warn!(?capacity, core = %self.core, error = %parse_failure, "arm core parts: invalid capacity of cpu");
                })
                .ok()?,
        })
    }
}
