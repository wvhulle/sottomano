use bytesize::ByteSize;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::AlertWatch},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    notification_toasts::ongoing_toast::{NotificationProgress, SeverityToast},
};
use sottomano_system_readings::{
    SnapshotSource, disk_storage::mounted_filesystem_usage::FilesystemUsage,
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity, SeverityLimits},
};

use super::{MountedFilesystem, StorageInteraction, StorageSource};
use crate::{
    group_indicators::{
        gauge::percent_fill,
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutGauge},
        panel_node::{Held, Indicator, PanelNode, Refresh},
    },
    panel_menus::storage_menu::storage_space_group::StorageMessage,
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
    .with_state_toast(
        SeverityToast::new(Severity::Critical, "Disk almost full").with_progress(
            NotificationProgress::Measured(percent_fill(usage.used_pct())),
        ),
    )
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

pub struct FilesystemSpace<'model> {
    pub filesystem: &'model MountedFilesystem,
}

impl<'model> PanelNode<'model> for FilesystemSpace<'model> {
    type Message = StorageMessage;
    type Interaction = StorageInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(FilesystemUsage::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Folders(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.filesystem
            .usage
            .sections_described_by(filesystem_usage_hover_card)
    }
}

impl<'model> Indicator<'model> for FilesystemSpace<'model> {
    type Reading = FilesystemUsage;

    fn default_watch(&self) -> AlertWatch {
        AlertWatch::Watched
    }

    fn reading(&self) -> Held<'model, FilesystemUsage> {
        Held::from(&self.filesystem.usage)
    }

    fn readout(
        &self,
        usage: &'model FilesystemUsage,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let fill = percent_fill(usage.used_pct());
        IndicatorReadout {
            gauge: ReadoutGauge::Gauged { fill, live: fill },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        usage: &'model FilesystemUsage,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        filesystem_usage_alert(usage)
    }

    fn refresh(&self, _config: &Config) -> Refresh<StorageMessage, StorageInteraction> {
        Refresh::Interaction(StorageInteraction::Refresh(StorageSource::Usage(
            self.filesystem.mount.primary_mount_point().to_path_buf(),
        )))
    }
}
