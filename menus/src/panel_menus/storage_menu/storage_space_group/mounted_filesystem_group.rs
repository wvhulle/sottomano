use std::{iter::once, path::Path};

use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
};

use super::filesystem_usage::filesystem_usage_alert;
use crate::{
    group_indicators::panel_node::NodeAlerts,
    panel_menus::storage_menu::{
        StorageSpaceGroup,
        storage_space_group::{
            MountedFilesystem, filesystem_properties::filesystem_property_alerts,
        },
    },
};

pub(super) fn mount_group_identity(primary_mount_point: &Path) -> IndicatorGroupIdentity {
    IndicatorGroupIdentity::durable(
        IndicatorGroupFamily::StorageSpace,
        primary_mount_point.display().to_string(),
    )
}

impl StorageSpaceGroup {
    pub(super) fn mount_alerts(
        filesystem: &MountedFilesystem,
        locale: Locale,
        clock: Clock,
    ) -> NodeAlerts {
        let primary_mount_point = filesystem.mount.primary_mount_point();
        filesystem
            .usage
            .get()
            .into_iter()
            .flat_map(|usage| {
                once(filesystem_usage_alert(usage)).chain(filesystem_property_alerts(usage, locale))
            })
            .map(|alert| {
                alert.node_alerts(mount_group_identity(primary_mount_point), locale, clock)
            })
            .collect()
    }
}
