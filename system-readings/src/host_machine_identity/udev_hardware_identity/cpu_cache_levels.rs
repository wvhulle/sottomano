use std::{
    collections::HashSet,
    fmt::{Display, Formatter, Result as FmtResult},
    str::FromStr,
};

use bytesize::ByteSize;
use udev::Device;

use crate::{
    cpu_memory_compute::{CoreDevice, core_devices},
    system_protocol_clients::udev_device_attributes::DeviceAttributes,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CacheKind {
    Data,
    Instruction,
    Unified,
}

#[derive(Debug)]
pub struct UnknownCacheKind;

impl FromStr for CacheKind {
    type Err = UnknownCacheKind;

    fn from_str(kind: &str) -> Result<Self, UnknownCacheKind> {
        match kind {
            "Data" => Ok(CacheKind::Data),
            "Instruction" => Ok(CacheKind::Instruction),
            "Unified" => Ok(CacheKind::Unified),
            _ => Err(UnknownCacheKind),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CachePosition {
    pub level: u8,
    pub kind: CacheKind,
}

impl Display for CachePosition {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        let level = self.level;
        match self.kind {
            CacheKind::Data => write!(formatter, "L{level} data"),
            CacheKind::Instruction => write!(formatter, "L{level} instruction"),
            CacheKind::Unified => write!(formatter, "L{level}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct CacheInstance {
    pub(super) position: CachePosition,
    pub(super) size: ByteSize,
    pub(super) shared_cpus: String,
}

impl CacheInstance {
    fn read(core: &Device, index: u32) -> Option<Self> {
        let attribute = |name: &str| format!("cache/index{index}/{name}");
        let text = |name: &str| core.attribute_text(&attribute(name));
        let number = |name: &str| core.parsed_attribute::<u64>(&attribute(name));
        Some(CacheInstance {
            position: CachePosition {
                level: u8::try_from(number("level")?)
                    .inspect_err(|conversion_failure| {
                        tracing::warn!(core = %core.syspath().display(), %index, error = %conversion_failure, "cpu caches: cache level out of range");
                    })
                    .ok()?,
                kind: text("type")?
                    .parse()
                    .inspect_err(|unknown_kind: &UnknownCacheKind| {
                        tracing::warn!(?unknown_kind, "cpu cache kind not recognised");
                    })
                    .ok()?,
            },
            size: ByteSize::b(
                number("ways_of_associativity")?
                    * number("number_of_sets")?
                    * number("coherency_line_size")?
                    * number("physical_line_partition")?,
            ),
            shared_cpus: text("shared_cpu_list")?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheInstances {
    pub size: ByteSize,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheLevel {
    pub position: CachePosition,
    pub instances: Vec<CacheInstances>,
}

impl From<&[CacheInstance]> for CacheLevel {
    fn from(instances: &[CacheInstance]) -> Self {
        CacheLevel {
            position: instances[0].position,
            instances: instances
                .chunk_by(|earlier_instance, later_instance| {
                    earlier_instance.size == later_instance.size
                })
                .map(|same_size| CacheInstances {
                    size: same_size[0].size,
                    count: same_size.len(),
                })
                .collect(),
        }
    }
}

pub(super) fn cache_levels() -> Vec<CacheLevel> {
    let instances = core_devices()
        .into_iter()
        .flat_map(|CoreDevice { device, .. }| {
            (0u32..)
                .map_while(|index| {
                    device
                        .attribute_text(&format!("cache/index{index}/level"))
                        .map(|_| CacheInstance::read(&device, index))
                })
                .flatten()
                .collect::<Vec<CacheInstance>>()
        });
    grouped_cache_levels(instances)
}

fn grouped_cache_levels(instances: impl IntoIterator<Item = CacheInstance>) -> Vec<CacheLevel> {
    let mut distinct: Vec<CacheInstance> = instances
        .into_iter()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    distinct.sort_by(|earlier_instance, later_instance| {
        earlier_instance
            .position
            .cmp(&later_instance.position)
            .then(later_instance.size.cmp(&earlier_instance.size))
    });
    distinct
        .chunk_by(|earlier_instance, later_instance| {
            earlier_instance.position == later_instance.position
        })
        .map(CacheLevel::from)
        .collect()
}
