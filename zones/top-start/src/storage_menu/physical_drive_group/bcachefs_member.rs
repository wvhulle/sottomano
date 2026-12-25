use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::percent_fill,
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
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
    whole_disk_space_occupancy::{DiskSpaceOccupancy, DiskSpaceOccupancySource},
};
use sottomano_toml_config::{Config, severity::Severity};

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

impl From<&BcachefsMemberIndicator<'_>> for SectionBody {
    fn from(bcachefs_member_indicator: &BcachefsMemberIndicator<'_>) -> Self {
        let metadata_text = match bcachefs_member_indicator.device.allowed_data {
            AllowedDeviceData::DataAndMetadata => "data and metadata",
            AllowedDeviceData::DataOnly => "data only",
        };
        SectionBody::from(dictionary_table([
            LabeledValue::new(
                "Device label",
                bcachefs_member_indicator.device.label.clone(),
            ),
            LabeledValue::new(
                "Partition",
                bcachefs_member_indicator.device.partition.clone(),
            ),
            LabeledValue::new("State", bcachefs_member_indicator.device.state.clone())
                .level(bcachefs_member_indicator.writable_severity()),
            LabeledValue::new(
                "Used",
                Quantity::share(percent_fill(bcachefs_member_indicator.used_percent())),
            ),
            LabeledValue::new(
                "Free",
                Quantity::size(bcachefs_member_indicator.device.free),
            ),
            LabeledValue::new(
                "Capacity",
                Quantity::size(bcachefs_member_indicator.device.capacity),
            ),
            LabeledValue::new("Holds", metadata_text),
        ]))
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
    fn device<'node>(
        &self,
        space: &'node LatestSourceValue<DiskSpaceOccupancySource>,
    ) -> Option<&'node BcachefsDeviceSpace> {
        member_devices(space.get()?).find(|device| device.partition == self.partition)
    }

    pub fn member_alert<Message>(device: &BcachefsDeviceSpace) -> NodeAlert<Message> {
        NodeAlert::from(BcachefsMemberIndicator { device }.writable_severity())
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        space: &LatestSourceValue<DiskSpaceOccupancySource>,
        clock: Clock,
    ) -> Element<'node, NodeStateMessage> {
        let look = match self.device(space) {
            Some(device) => StatusLook {
                severity: BcachefsMemberIndicator { device }.writable_severity(),
                ..StatusLook::default()
            },
            None => StatusLook::default(),
        };
        let look = self.state.recovery.shown_look(look, clock);

        IconGlyph::from(Phosphor::HardDrives(Weight::Regular))
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        space: &'node LatestSourceValue<DiskSpaceOccupancySource>,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(space).view(config, |_occupancy| match self.device(space) {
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
    type FromParent<'parent> = &'parent LatestSourceValue<DiskSpaceOccupancySource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, from_parent, clock))
                    .value(self.value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, from_parent, clock))
                .value(self.value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for BcachefsMember {
    fn name(&self) -> NodeName {
        NodeName::Named(self.partition.clone().into())
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let space = from_parent;
        let sections = [space.section(|_| match self.device(space) {
            Some(device) => SectionBody::from(&BcachefsMemberIndicator { device }),
            None => SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("the member is no longer listed".into()),
            },
        })];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
