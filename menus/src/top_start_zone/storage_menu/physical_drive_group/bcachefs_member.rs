use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_text,
    },
};
use sottomano_system_readings::disk_storage::{
    bcachefs_filesystem_space::{AllowedDeviceData, BcachefsDeviceSpace},
    whole_disk_space_occupancy::DiskSpaceOccupancy,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::disk_drive_card::DiskReadings;
use crate::group_indicators::{
    gauge::percent_fill,
    indicator_alert::NodeAlert,
    node_tree::{
        HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, NodeValue,
        PanelItem, PanelNode, PlacedReading,
    },
};

const WRITABLE_MEMBER_STATE: &str = "rw";

struct BcachefsMemberIndicator<'view> {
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

impl BcachefsMemberIndicator<'_> {
    fn hover_card(&self) -> Vec<Section> {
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

pub fn member_devices(
    occupancy: &DiskSpaceOccupancy,
) -> impl Iterator<Item = &BcachefsDeviceSpace> {
    occupancy
        .filesystem_shares
        .iter()
        .flat_map(|share| &share.bcachefs_members)
}

pub struct BcachefsMember {
    pub partition: String,
    pub state: IndicatorState,
}

impl BcachefsMember {
    fn device<'node>(&self, readings: &'node DiskReadings) -> Option<&'node BcachefsDeviceSpace> {
        member_devices(readings.space.get()?).find(|device| device.partition == self.partition)
    }

    pub fn member_alert<Message>(&self, device: &BcachefsDeviceSpace) -> NodeAlert<Message> {
        NodeAlert::from(BcachefsMemberIndicator { device }.writable_severity())
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        readings: &DiskReadings,
    ) -> Element<'node, NodeStateMessage> {
        let look = match self.device(readings) {
            Some(device) => StatusLook {
                severity: BcachefsMemberIndicator { device }.writable_severity(),
                ..StatusLook::default()
            },
            None => StatusLook::default(),
        };

        IconGlyph::from(Phosphor::HardDrives(Weight::Regular))
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        readings: &'node DiskReadings,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(&readings.space).view(config, |_occupancy| match self.device(readings) {
            Some(device) => panel_text(
                &config.theme.font,
                format!(
                    "{} free",
                    Quantity::size(device.free).localized_text(config.calendar.locale)
                ),
            )
            .into(),
            None => Space::new().into(),
        })
    }
}

impl PanelNode for BcachefsMember {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, DiskReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, DiskReadings>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, input.reading))
                    .value(self.value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config, input.reading))
                .value(self.value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.reading),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}

impl HoverCarded for BcachefsMember {
    type CardInput<'input> = PlacedReading<'input, DiskReadings>;

    fn name(&self) -> NodeName {
        NodeName::Named(self.partition.clone().into())
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = {
            let member_sections = match self.device(readings) {
                Some(device) => BcachefsMemberIndicator { device }.hover_card(),
                None => Vec::new(),
            };
            readings.space.hover_card_with(member_sections)
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
