use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::Element;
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
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_readings::{
    SnapshotSource, disk_storage::whole_disk_space_occupancy::DiskSpaceOccupancy,
};
use sottomano_toml_config::Config;

use super::disk_drive_card::DiskReadings;
use crate::group_indicators::{
    gauge::{Gauge, percent_fill},
    node_tree::{
        HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, NodeValue,
        PanelItem, PanelNode, PlacedReading,
    },
};

fn disk_space_hover_card(occupancy: &DiskSpaceOccupancy) -> Vec<Section> {
    let summary = Section::new(
        "Usage",
        dictionary_table([
            LabeledValue::new("Disk", occupancy.disk.as_str()),
            LabeledValue::new("Used", Quantity::share(percent_fill(occupancy.used_pct()))),
            LabeledValue::new("Free", Quantity::size(occupancy.free())),
            LabeledValue::new("Capacity", Quantity::size(occupancy.capacity)),
        ]),
    );
    let filesystem_shares = Section::new(
        "Used by filesystem",
        dictionary_table(occupancy.filesystem_shares.iter().map(|share| {
            LabeledValue::new(
                format!("{} ({})", share.mount_point.display(), share.fs_type),
                Quantity::size(share.used_on_disk),
            )
        })),
    );
    if occupancy.filesystem_shares.is_empty() {
        return vec![summary];
    }
    vec![summary, filesystem_shares]
}

pub struct DiskSpace {
    pub state: IndicatorState,
}

impl DiskSpace {
    pub fn value_view<'node, Message: 'node>(
        config: &'node Config,
        readings: &'node DiskReadings,
    ) -> Element<'node, Message> {
        NodeValue::from(&readings.space).view(config, |occupancy| {
            Gauge::new(
                percent_fill(occupancy.used_pct()),
                StatusLook::default(),
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        })
    }
}

impl PanelNode for DiskSpace {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, DiskReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, DiskReadings>,
    ) -> Element<'node, NodeStateMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::HardDrive(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(Self::value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config))
                .value(Self::value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => Self::value_view(config, input.reading),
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

impl HoverCarded for DiskSpace {
    type CardInput<'input> = PlacedReading<'input, DiskReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(DiskSpaceOccupancy::NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = { readings.space.sections_described_by(disk_space_hover_card) };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
