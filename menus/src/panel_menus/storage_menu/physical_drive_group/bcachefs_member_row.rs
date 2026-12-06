use chrono::Locale;
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::disk_storage::{
    bcachefs_filesystem_space::{AllowedDeviceData, BcachefsDeviceSpace},
    block_filesystem_mounts::KernelDevice,
};
use sottomano_toml_config::severity::Severity;

use super::{
    DiskGroupNode, DriveInteraction, DriveSource, PhysicalDiskSamples, PhysicalDriveGroup,
};
use crate::group_indicators::{
    gauge::percent_fill,
    group_indicator::{GroupIndicator, IndicatorRefresh},
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::GroupEvent,
    panel_node::{Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
};

const WRITABLE_MEMBER_STATE: &str = "rw";

pub(super) struct BcachefsMemberIndicator<'view> {
    pub device: &'view BcachefsDeviceSpace,
}

impl BcachefsMemberIndicator<'_> {
    fn writable_severity(&self) -> Severity {
        if self.device.state == WRITABLE_MEMBER_STATE {
            Severity::Normal
        } else {
            Severity::Warning
        }
    }

    fn used_percent(&self) -> i64 {
        let capacity = self.device.capacity.as_u64();
        if capacity == 0 {
            return 0;
        }
        let used = capacity
            .checked_sub(self.device.free.as_u64())
            .expect("the source rejects members with more reusable than total buckets");
        (used as f64 * 100.0 / capacity as f64).round() as i64
    }
}

impl<'view> BcachefsMemberIndicator<'view> {
    pub(super) fn indicator(self, locale: Locale) -> GroupIndicator<'view> {
        GroupIndicator::glyph_only(
            self.device.partition.clone(),
            Phosphor::HardDrives(Weight::Regular).into(),
        )
        .with_severity(self.writable_severity())
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled(format!(
                "{} free",
                Quantity::size(self.device.free).localized_text(locale)
            )),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub(super) fn hover_card(&self) -> Vec<Section> {
        let metadata_text = match self.device.allowed_data {
            AllowedDeviceData::DataAndMetadata => "data and metadata",
            AllowedDeviceData::DataOnly => "data only",
        };
        vec![Section::new(
            "Device",
            dictionary_table([
                LabeledValue::new("Device label", self.device.label.clone()),
                LabeledValue::new("Partition", self.device.partition.clone()),
                LabeledValue::new("State", self.device.state.clone())
                    .level(self.writable_severity()),
                LabeledValue::new("Used", Quantity::share(percent_fill(self.used_percent()))),
                LabeledValue::new("Free", Quantity::size(self.device.free)),
                LabeledValue::new("Capacity", Quantity::size(self.device.capacity)),
                LabeledValue::new("Holds", metadata_text),
            ]),
        )]
    }
}

impl PhysicalDriveGroup {
    pub(super) fn bcachefs_member_rows<'view>(
        disk: &'view KernelDevice,
        samples: &'view PhysicalDiskSamples,
        locale: Locale,
    ) -> Vec<GroupIndicator<'view>> {
        Self::member_indicators(disk, samples, locale).collect()
    }

    fn member_indicators<'view>(
        disk: &'view KernelDevice,
        samples: &'view PhysicalDiskSamples,
        locale: Locale,
    ) -> impl Iterator<Item = GroupIndicator<'view>> {
        samples
            .space
            .get()
            .into_iter()
            .flat_map(|occupancy| &occupancy.filesystem_shares)
            .flat_map(|share| &share.bcachefs_members)
            .map(move |device| {
                BcachefsMemberIndicator { device }
                    .indicator(locale)
                    .with_hover_card(Box::new(move |_| {
                        samples
                            .space
                            .hover_card_with(BcachefsMemberIndicator { device }.hover_card())
                    }))
                    .refreshed_by(DriveInteraction::Refresh(DriveSource::Space(
                        disk.name.clone(),
                    )))
            })
    }
}

pub struct BcachefsMemberRow<'model> {
    pub group: DiskGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for BcachefsMemberRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
