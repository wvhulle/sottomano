use std::{iter::once, path::Path};

use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
};

use super::{
    FILESYSTEM_USAGE_GLYPH, MountedFilesystem, StorageInteraction, StorageSpaceGroup,
    filesystem_property_indicators::filesystem_property_alerts,
    filesystem_usage_indicator::{filesystem_usage_alert, filesystem_usage_indicator},
    mount_group_title,
};
use crate::group_indicators::{
    indicator_group_content::{IndicatorGroupContent, IndicatorGroupExpansionMessage},
    panel_node::NodeAlerts,
};

fn mount_group_identity(primary_mount_point: &Path) -> IndicatorGroupIdentity {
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
                alert.node_alerts(
                    mount_group_identity(primary_mount_point),
                    StorageInteraction::MountExpansion {
                        mount_point: primary_mount_point.to_path_buf(),
                        expansion: IndicatorGroupExpansionMessage::Expand,
                    },
                    locale,
                    clock,
                )
            })
            .collect()
    }

    pub(super) fn mount_group(
        filesystem: &MountedFilesystem,
        locale: Locale,
    ) -> IndicatorGroupContent<'_> {
        let primary_mount_point = filesystem.mount.primary_mount_point();
        let headline_indicator = Self::wired_filesystem_usage_indicator(
            filesystem,
            filesystem.usage.indicator(
                |held_snapshot| filesystem_usage_indicator(held_snapshot),
                FILESYSTEM_USAGE_GLYPH.into(),
            ),
        )
        .with_headline_glyph(Phosphor::Archive(Weight::Regular).into());
        let owned_mount_point = primary_mount_point.to_path_buf();
        IndicatorGroupContent::expandable_instance(
            mount_group_identity(primary_mount_point),
            mount_group_title(primary_mount_point),
            headline_indicator,
            &filesystem.expansion,
            move |expansion| StorageInteraction::MountExpansion {
                mount_point: owned_mount_point.clone(),
                expansion,
            },
            move || {
                [
                    Self::filesystem_usage_listing(filesystem),
                    Self::filesystem_property_listing(filesystem, locale),
                    Self::subvolume_usage_listing(filesystem, locale),
                    Self::snapshot_deletion_listing(filesystem),
                ]
                .into_iter()
                .collect()
            },
        )
    }
}
