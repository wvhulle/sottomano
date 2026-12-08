use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
    PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::cpu_memory_compute::pci_gpu_samples::{
    GpuPowerDraw, GpuPowerLimit, GpuPowerReading,
};
use sottomano_toml_config::Config;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{f64::Power, power::watt},
};

use super::gpu_device_access::GpuDevice;

fn watt_text(power: Power) -> String {
    format!("{:.0}", power.into_format_args(watt, Abbreviation))
}

pub fn gpu_power_section(power: &GpuPowerDraw) -> SectionBody {
    SectionBody::from(dictionary_table(
        [
            Some(LabeledValue::new(
                "Draw",
                Quantity::power(power.draw).decimals(0),
            )),
            match power.limit {
                GpuPowerLimit::Enforced(limit) => Some(LabeledValue::new(
                    "Limit",
                    Quantity::power(limit).decimals(0),
                )),
                GpuPowerLimit::NotExposed => None,
            },
        ]
        .into_iter()
        .flatten(),
    ))
}

pub struct GpuPower {
    pub state: IndicatorState,
}

impl GpuPower {}

impl PanelNode for GpuPower {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent GpuDevice;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            device: &'node GpuDevice,
        ) -> Element<'node, NodeStateMessage> {
            device
                .snapshot_value()
                .unlisted_while_missing()
                .view(config, |_snapshot| match device.power_label() {
                    Some(power_label) => {
                        panel_text(&config.theme.font, watt_text(power_label.draw)).into()
                    }
                    None => Space::new().into(),
                })
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::Lightning(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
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

impl CardedNode for GpuPower {
    fn name(&self) -> NodeName {
        NodeName::fixed("GPU power")
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let device = from_parent;
        let sections = [
            device.snapshot_section(|gpu_snapshot| match gpu_snapshot.power_draw {
                GpuPowerReading::Drawing(draw) => gpu_power_section(&GpuPowerDraw {
                    draw,
                    limit: device.model.power_limit,
                }),
                GpuPowerReading::NotExposed => SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Paragraph("the driver reports no power draw".into()),
                },
            }),
        ];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
