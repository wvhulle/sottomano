use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::systemd_units_journal::{ScopedSystemdUnit, SystemdUnitScope};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LlamaServerFact {
    LoadedModel,
    GenerationRate,
    BusySlots,
    ContextFill,
    ServerSwitch,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct LlamaServerKey {
    pub unit: ScopedSystemdUnit,
    pub fact: LlamaServerFact,
}

impl Display for LlamaServerKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self.unit.scope {
            SystemdUnitScope::UserSession => {}
            SystemdUnitScope::SystemWide => formatter.write_str("system ")?,
        }
        formatter.write_str(self.unit.unit_name.trim_end_matches(".service"))?;
        formatter.write_str(match self.fact {
            LlamaServerFact::LoadedModel => " loaded model",
            LlamaServerFact::GenerationRate => " generation rate",
            LlamaServerFact::BusySlots => " busy slots",
            LlamaServerFact::ContextFill => " context fill",
            LlamaServerFact::ServerSwitch => "",
        })
    }
}
