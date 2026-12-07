use bytesize::ByteSize;
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    notification_toasts::ongoing_toast::{NotificationProgress, SeverityToast},
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_readings::{
    SnapshotSource, disk_storage::mounted_filesystem_usage::FilesystemUsage,
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity, SeverityLimits},
};

use super::mounted_filesystem_group::FilesystemReadings;
use crate::group_indicators::{
    gauge::{Gauge, percent_fill},
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode,
    },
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

pub fn filesystem_usage_alert<Message>(usage: &FilesystemUsage) -> NodeAlert<Message> {
    NodeAlert::crossing(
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

fn filesystem_usage_hover_card(usage: &FilesystemUsage) -> Vec<Section> {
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

pub struct FilesystemSpace {
    pub state: IndicatorState,
}

impl FilesystemSpace {
    pub fn value_view<'node, Message: 'node>(
        config: &'node Config,
        readings: &'node FilesystemReadings,
    ) -> Element<'node, Message> {
        NodeValue::from(&readings.usage).view(config, |usage| {
            Gauge::new(
                percent_fill(usage.used_pct()),
                StatusLook {
                    severity: Crossing::Below.severity(&usage.free, &free_space_limits(usage)),
                    ..StatusLook::default()
                },
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        })
    }
}

impl PanelNode for FilesystemSpace {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent FilesystemReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn icon_view<'node>(
            config: &Config,
            readings: &FilesystemReadings,
        ) -> Element<'node, NodeStateMessage> {
            let look = match readings.usage.get() {
                Some(usage) => StatusLook {
                    severity: Crossing::Below.severity(&usage.free, &free_space_limits(usage)),
                    ..StatusLook::default()
                },
                None => StatusLook::default(),
            };

            IconGlyph::from(Phosphor::Folders(Weight::Regular))
                .view(config.theme.font.icon_size_px, look.glyph_color())
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, from_parent))
                    .value(Self::value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, from_parent))
                .value(Self::value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Self::value_view(config, from_parent),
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

impl CardedNode for FilesystemSpace {
    fn name(&self) -> NodeName {
        NodeName::fixed(FilesystemUsage::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let readings = from_parent;
        let sections = {
            readings
                .usage
                .sections_described_by(filesystem_usage_hover_card)
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
