use std::{iter::once, path::Path};

use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
};

use super::{
    FILESYSTEM_USAGE_GLYPH, MountedFilesystem, StorageSpaceGroup,
    filesystem_property_row::filesystem_property_alerts,
    filesystem_usage_row::{filesystem_usage_alert, filesystem_usage_indicator},
};
use crate::group_indicators::{group_indicator::GroupIndicator, panel_node::NodeAlerts};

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

    pub(super) fn mount_headline(filesystem: &MountedFilesystem) -> GroupIndicator<'_> {
        Self::wired_filesystem_usage_indicator(
            filesystem,
            filesystem.usage.indicator(
                |held_snapshot| filesystem_usage_indicator(held_snapshot),
                FILESYSTEM_USAGE_GLYPH.into(),
            ),
        )
        .with_headline_glyph(Phosphor::Archive(Weight::Regular).into())
    }
}
