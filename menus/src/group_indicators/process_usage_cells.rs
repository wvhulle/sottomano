use std::time::SystemTime;

use bytesize::ByteSize;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::value_cells::{LabeledValue, ValueCell},
    localized_text::localized_quantities::{DisplayUnit, Quantity},
};
use sottomano_system_readings::system_protocol_clients::procfs_process_tree::ProcessTreeCpuLoad;
use uom::si::ratio::percent;

#[must_use]
pub(crate) fn cpu_share_quantity(cpu_load: ProcessTreeCpuLoad) -> Option<Quantity> {
    match cpu_load {
        ProcessTreeCpuLoad::AwaitingSecondSample => None,
        ProcessTreeCpuLoad::BusyShare(share) => {
            let percent_of_core = share.get::<percent>();
            let decimals = u8::from(percent_of_core < 10.0);
            Some(Quantity::measured(
                percent_of_core,
                DisplayUnit::Percent,
                decimals,
            ))
        }
    }
}

#[must_use]
pub(crate) fn approximate_memory_text(resident_memory: ByteSize) -> String {
    format!("~{resident_memory}")
}

#[must_use]
pub(crate) fn uptime_entry(clock: Clock, started_at: SystemTime) -> Option<LabeledValue> {
    let Ok(uptime) = clock.wall.duration_since(started_at) else {
        return None;
    };
    Some(LabeledValue::new("Uptime", ValueCell::duration(uptime)))
}
