use udev::Device;
use uom::si::{
    f64::Information,
    information::{kibibyte, mebibyte},
};

use super::cpulist;
use crate::system_protocol_clients::udev_device_attributes::DeviceAttributes;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum LastLevelCache {
    NotExposed,
    Shared(SharedCache),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct SharedCache {
    pub(super) level: u32,
    pub(super) size: Information,
    pub(super) sharing_cpus: Vec<u32>,
}

impl SharedCache {
    pub(super) fn read_last_level(core: &Device) -> LastLevelCache {
        (0u32..)
            .map_while(|index| {
                let attribute = |name: &str| format!("cache/index{index}/{name}");
                let level = core.parsed_attribute(&attribute("level"))?;
                Some(
                    core.attribute_text(&attribute("size"))
                        .and_then(|size_text| parse_cache_size(&size_text))
                        .zip(core.attribute_text(&attribute("shared_cpu_list")))
                        .map(|(size, sharing_list)| SharedCache {
                            level,
                            size,
                            sharing_cpus: cpulist(&sharing_list).collect(),
                        }),
                )
            })
            .flatten()
            .max_by_key(|cache| cache.level)
            .map_or(LastLevelCache::NotExposed, LastLevelCache::Shared)
    }
}

pub(super) fn parse_cache_size(text: &str) -> Option<Information> {
    let parsed_size = if let Some(kibibytes) = text.strip_suffix('K') {
        kibibytes.parse().map(Information::new::<kibibyte>)
    } else if let Some(mebibytes) = text.strip_suffix('M') {
        mebibytes.parse().map(Information::new::<mebibyte>)
    } else {
        tracing::warn!(?text, "cpu topology: cache size lacks a K or M unit");
        return None;
    };
    parsed_size
        .inspect_err(|parse_failure| {
            tracing::warn!(?text, error = %parse_failure, "cpu topology: invalid cache size");
        })
        .ok()
}
