use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::{Gauge, percent_fill},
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
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    disk_storage::whole_disk_space_occupancy::{
        DiskSpaceOccupancy, DiskSpaceOccupancySource, FilesystemShares,
    },
};
use sottomano_toml_config::Config;

fn disk_space_section(occupancy: &DiskSpaceOccupancy) -> SectionBody {
    SectionBody::from(dictionary_table([
        LabeledValue::new("Disk", occupancy.disk.as_str()),
        LabeledValue::new("Used", Quantity::share(percent_fill(occupancy.used_pct()))),
        LabeledValue::new("Free", Quantity::size(occupancy.free())),
        LabeledValue::new("Capacity", Quantity::size(occupancy.capacity)),
    ]))
}

fn filesystem_shares_section(shares: &FilesystemShares) -> SectionBody {
    if shares.shares.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no mounted filesystems on this disk".into()),
        };
    }
    SectionBody::from(dictionary_table(shares.shares.iter().map(|share| {
        LabeledValue::new(
            format!("{} ({})", share.mount_point.display(), share.fs_type),
            Quantity::size(share.used_on_disk),
        )
    })))
}

pub struct DiskSpace {
    pub state: IndicatorState,
}

impl DiskSpace {
    pub fn value_view<'node, Message: 'node>(
        config: &'node Config,
        space: &'node LatestSourceValue<DiskSpaceOccupancySource>,
    ) -> Element<'node, Message> {
        NodeValue::from(space).view(config, |occupancy| {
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
    type FromParent<'parent> = &'parent LatestSourceValue<DiskSpaceOccupancySource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::HardDrive(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(Self::value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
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

impl CardedNode for DiskSpace {
    fn name(&self) -> NodeName {
        NodeName::fixed(DiskSpaceOccupancySource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let space = from_parent;
        self.gestures(config, from_parent).hover_card([
            space.section(disk_space_section),
            space.titled_section("Used by filesystem", |space_value| {
                filesystem_shares_section(&FilesystemShares::from(space_value))
            }),
        ])
    }
}
