use std::path::Path;

use sottomano_surfaces::indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity};

pub(super) fn mount_group_identity(primary_mount_point: &Path) -> IndicatorGroupIdentity {
    IndicatorGroupIdentity::durable(
        IndicatorGroupFamily::StorageSpace,
        primary_mount_point.display().to_string(),
    )
}
