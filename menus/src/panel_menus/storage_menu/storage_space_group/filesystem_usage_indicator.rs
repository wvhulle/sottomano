use bytesize::ByteSize;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    notification_toasts::ongoing_toast::{NotificationProgress, SeverityToast},
};
use sottomano_system_readings::{
    SnapshotSource, disk_storage::mounted_filesystem_usage::FilesystemUsage,
};
use sottomano_toml_config::severity::{Crossing, Severity, SeverityLimits};

use super::{
    FILESYSTEM_USAGE_GLYPH, MountedFilesystem, StorageInteraction, StorageSource, StorageSpaceGroup,
};
use crate::group_indicators::{
    gauge::percent_fill, group_indicator::GroupIndicator, indicator_alert::IndicatorAlert,
    indicator_drawing::ReadoutGauge,
};

const FREE_WARN: ByteSize = ByteSize::gb(100);
const FREE_CRITICAL: ByteSize = ByteSize::gb(2);
const FREE_WARN_SHARE: f64 = 0.2;
const FREE_CRITICAL_SHARE: f64 = 0.05;

fn free_space_limits(usage: &FilesystemUsage) -> SeverityLimits<ByteSize> {
    let capped_by_capacity = |absolute_threshold: ByteSize, capacity_share: f64| {
        absolute_threshold.min(ByteSize::b(
            (usage.total.as_u64() as f64 * capacity_share) as u64,
        ))
    };
    SeverityLimits {
        warning: capped_by_capacity(FREE_WARN, FREE_WARN_SHARE),
        critical: capped_by_capacity(FREE_CRITICAL, FREE_CRITICAL_SHARE),
    }
}

pub(crate) fn filesystem_usage_alert(usage: &FilesystemUsage) -> IndicatorAlert {
    IndicatorAlert::crossing(
        FilesystemUsage::NAME,
        Crossing::Below,
        &usage.free,
        &free_space_limits(usage),
        |free| format!("{free} free"),
    )
    .also_from_menu_handle()
    .with_state_toast(
        SeverityToast::new(Severity::Critical, "Disk almost full").with_progress(
            NotificationProgress::Measured(percent_fill(usage.used_pct())),
        ),
    )
}

pub(crate) fn filesystem_usage_indicator(usage: &FilesystemUsage) -> GroupIndicator<'_> {
    let fill = percent_fill(usage.used_pct());
    GroupIndicator::glyph_only(
        FilesystemUsage::NAME,
        Phosphor::Folders(Weight::Regular).into(),
    )
    .with_alert(filesystem_usage_alert(usage))
    .with_gauge(ReadoutGauge::Gauged { fill, live: fill })
    .with_hover_card(Box::new(move |_| filesystem_usage_hover_card(usage)))
}

pub(crate) fn filesystem_usage_hover_card(usage: &FilesystemUsage) -> Vec<Section> {
    vec![Section::new(
        "Space",
        dictionary_table([
            LabeledValue::new("Used", Quantity::share(percent_fill(usage.used_pct()))),
            LabeledValue::new("Free", Quantity::size(usage.free))
                .level(Crossing::Below.severity(&usage.free, &free_space_limits(usage))),
            LabeledValue::new("Total", Quantity::size(usage.total)),
        ]),
    )]
}

impl StorageSpaceGroup {
    pub(super) fn filesystem_usage_rows(filesystem: &MountedFilesystem) -> Vec<GroupIndicator<'_>> {
        filesystem
            .usage
            .indicator_rows(
                |held_snapshot| vec![filesystem_usage_indicator(held_snapshot)],
                FILESYSTEM_USAGE_GLYPH.into(),
            )
            .into_iter()
            .map(|usage_row| Self::wired_filesystem_usage_indicator(filesystem, usage_row))
            .collect()
    }

    pub(super) fn wired_filesystem_usage_indicator<'view>(
        filesystem: &'view MountedFilesystem,
        usage_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        usage_indicator
            .with_hover_card(Box::new(move |_| {
                filesystem
                    .usage
                    .sections_described_by(filesystem_usage_hover_card)
            }))
            .refreshed_by(StorageInteraction::Refresh(StorageSource::Usage(
                filesystem.mount.primary_mount_point().to_path_buf(),
            )))
    }
}
