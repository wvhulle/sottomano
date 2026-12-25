use std::{collections::HashMap, process::Command};

use procfs::{CpuInfo, Current};
use serde_json::Value;
use sottomano_app_integration::finished_commands::successful_stdout;

use crate::host_machine_identity::udev_hardware_identity::{
    HardwareText,
    cpu_cache_levels::{CacheLevel, cache_levels},
    reported,
};

const INXI_PROGRAM: &str = "inxi";
const INXI_CPU_REPORT_ARGS: [&str; 8] = [
    "--tty",
    "--cpu",
    "-xxx",
    "-a",
    "--output",
    "json",
    "--output-file",
    "print",
];

fn cpuinfo_field<'cpuinfo>(
    core: &HashMap<&str, &'cpuinfo str>,
    name: &str,
) -> Option<&'cpuinfo str> {
    core.get(name).copied()
}

fn cpuinfo_text(core: &HashMap<&str, &str>, name: &str) -> HardwareText {
    cpuinfo_field(core, name).map_or(HardwareText::Unreported, reported)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CpuModel {
    pub identity: CpuIdentity,
    pub architecture: CpuArchitecture,
    pub topology: CpuCoreCounts,
    pub caches: Vec<CacheLevel>,
}

impl CpuModel {
    #[must_use]
    pub fn current() -> Self {
        let cpuinfo = CpuInfo::current()
            .inspect_err(|cpuinfo_failure| {
                tracing::warn!(error = %cpuinfo_failure, "cpu model: cannot read cpuinfo");
            })
            .ok();
        let first_core = cpuinfo
            .as_ref()
            .and_then(|cpuinfo| cpuinfo.get_info(0))
            .unwrap_or_default();
        CpuModel {
            identity: CpuIdentity::parse(&first_core),
            architecture: CpuArchitecture::current(),
            topology: CpuCoreCounts::parse(&first_core),
            caches: cache_levels(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CpuIdentity {
    pub vendor: CpuVendor,
    pub name: HardwareText,
    pub microcode: HardwareText,
}

impl CpuIdentity {
    fn parse(first_core: &HashMap<&str, &str>) -> Self {
        CpuIdentity {
            vendor: CpuVendor::reported_by_core(first_core),
            name: cpuinfo_text(first_core, "model name"),
            microcode: cpuinfo_text(first_core, "microcode"),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CpuVendor {
    Amd,
    Intel,
    Arm,
    Apple,
    Qualcomm,
    HiSilicon,
    #[default]
    Unrecognised,
}

impl CpuVendor {
    fn reported_by_core(first_core: &HashMap<&str, &str>) -> Self {
        match cpuinfo_field(first_core, "vendor_id") {
            Some("AuthenticAMD") => return CpuVendor::Amd,
            Some("GenuineIntel") => return CpuVendor::Intel,
            _ => {}
        }
        match cpuinfo_field(first_core, "CPU implementer") {
            Some("0x41") => CpuVendor::Arm,
            Some("0x61") => CpuVendor::Apple,
            Some("0x51") => CpuVendor::Qualcomm,
            Some("0x48") => CpuVendor::HiSilicon,
            _ => CpuVendor::Unrecognised,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CpuCoreCounts {
    Counted {
        cores: u32,
        threads: u32,
    },
    #[default]
    UnlistedInCpuinfo,
}

impl CpuCoreCounts {
    fn parse(first_core: &HashMap<&str, &str>) -> Self {
        let count = |name| {
            let count_text = cpuinfo_field(first_core, name)?;
            count_text
                .parse()
                .inspect_err(|parse_failure| {
                    tracing::warn!(%name, ?count_text, error = %parse_failure, "cpu model: invalid count");
                })
                .ok()
        };
        let Some(cores) = count("cpu cores") else {
            return CpuCoreCounts::UnlistedInCpuinfo;
        };
        let Some(threads) = count("siblings") else {
            return CpuCoreCounts::UnlistedInCpuinfo;
        };
        CpuCoreCounts::Counted { cores, threads }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CpuArchitecture {
    pub microarchitecture: HardwareText,
    pub process: HardwareText,
    pub released: HardwareText,
    pub x86_64_level: HardwareText,
}

impl CpuArchitecture {
    fn current() -> Self {
        successful_stdout(INXI_PROGRAM, Command::new(INXI_PROGRAM).args(INXI_CPU_REPORT_ARGS).output())
            .inspect_err(|command_failure| {
                tracing::debug!(%INXI_PROGRAM, error = %command_failure, "cpu architecture: cannot run");
            })
            .ok()
            .and_then(|report| {
                serde_json::from_str(&report)
                    .inspect_err(|json_failure| {
                        tracing::warn!(%INXI_PROGRAM, error = %json_failure, "cpu architecture: invalid json report");
                    })
                    .ok()
            })
            .map(|report| Self::from(&report))
            .unwrap_or_default()
    }
}

impl From<&Value> for CpuArchitecture {
    fn from(report: &Value) -> Self {
        let field = |name| {
            inxi_field(report, name).map_or(HardwareText::Unreported, |text| reported(&text))
        };
        CpuArchitecture {
            microarchitecture: field("arch"),
            process: field("process"),
            released: field("built"),
            x86_64_level: field("level"),
        }
    }
}

fn inxi_field(report: &Value, name: &str) -> Option<String> {
    match report {
        Value::Array(entries) => entries.iter().find_map(|entry| inxi_field(entry, name)),
        Value::Object(fields) => fields.iter().find_map(|(key, value)| {
            match key.rsplit_once('#').map(|(_, field_name)| field_name) {
                Some(field_name) if field_name == name => inxi_scalar(value),
                _ => inxi_field(value, name),
            }
        }),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => None,
    }
}

fn inxi_scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
    }
}
