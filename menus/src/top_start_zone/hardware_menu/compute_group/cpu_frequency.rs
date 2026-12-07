use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Section, SectionTitle, dictionary_table, hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::{
    SnapshotSource,
    cpu_memory_compute::{cpu_clock_frequency::CpuClock, cpu_core_loads::CpuCoreLoads},
};
use sottomano_toml_config::Config;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{f64::Frequency, frequency::gigahertz},
};

use super::{
    ComputeReadings, chiplet_clock_table::ChipletClockTable, chiplet_live_state::ChipletLiveState,
    cpu_clock_limits::causes_text,
};
use crate::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

const CPU_CLOCK_GLYPH: Phosphor = Phosphor::WaveSine(Weight::Regular);

impl ChipletLiveState<'_> {
    pub fn clock_sections(
        &self,
        clock: &CpuClock,
        loads: &SubscribedSnapshot<CpuCoreLoads>,
    ) -> Vec<Section> {
        let chiplet_temperature_rows: Vec<LabeledValue> = clock
            .topology
            .core_groups
            .iter()
            .flat_map(|group| self.temperature_rows(group))
            .collect();
        let temperature_section = (!chiplet_temperature_rows.is_empty()).then(|| {
            Section::new(
                "Chiplet temperatures",
                dictionary_table(chiplet_temperature_rows),
            )
        });
        clock
            .topology
            .core_groups
            .iter()
            .enumerate()
            .map(|(position, group)| {
                let title = self.title(group);
                let table = ChipletClockTable {
                    clock,
                    loads,
                    group,
                }
                .clock_table();
                if position == 0 {
                    Section::new(
                        SectionTitle::captioned(
                            title,
                            "Cap appears only where a core's policy ceiling differs from the \
                             shared cap above. Limit lists causes the kernel publishes for that \
                             core alone; causes every CPU shares are listed once above. Firmware \
                             power and current limits are not published on every CPU, so a busy \
                             core below its cap with no listed cause is held back by something \
                             the kernel cannot see.",
                        ),
                        table,
                    )
                } else {
                    Section::new(title, table)
                }
            })
            .chain(temperature_section)
            .collect()
    }
}

pub struct CpuFrequency {
    pub state: IndicatorState,
}

impl CpuFrequency {}

impl PanelNode for CpuFrequency {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent ComputeReadings;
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
            readings: &'node ComputeReadings,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(&readings.cpu_clock).view(config, |cpu_clock| {
                match cpu_clock.average() {
                    Some(average) => panel_text(
                        &config.theme.font,
                        format!("{:.2}", average.into_format_args(gigahertz, Abbreviation)),
                    )
                    .into(),
                    None => Space::new().into(),
                }
            })
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(CPU_CLOCK_GLYPH).view(config.theme.font.icon_size_px, text_color)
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

impl CardedNode for CpuFrequency {
    fn name(&self) -> NodeName {
        NodeName::fixed(CpuClock::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let readings = from_parent;
        let sections: Vec<Section> = {
            let live = readings.live();
            let summary = readings.cpu_clock.sections_described_by(|cpu_clock| {
                let frequency = |key, frequency: Option<Frequency>| {
                    frequency.map(|frequency| {
                        LabeledValue::new(key, Quantity::clock_gigahertz(frequency))
                    })
                };
                let shared_causes = cpu_clock.shared_causes();
                vec![Section::new(
                    "Frequency",
                    dictionary_table(
                        [
                            frequency("min", cpu_clock.lowest()),
                            frequency("avg", cpu_clock.average()),
                            frequency("max", cpu_clock.highest()),
                            frequency("floor", cpu_clock.shared_floor()),
                            frequency("cap", cpu_clock.shared_ceiling()),
                            frequency("max hw", cpu_clock.shared_hardware_ceiling()),
                            causes_text(&shared_causes)
                                .map(|text| LabeledValue::new("limited by", text)),
                        ]
                        .into_iter()
                        .flatten(),
                    ),
                )]
            });
            let per_chiplet = readings.cpu_clock.sections_described_by(|cpu_clock| {
                live.clock_sections(cpu_clock, &readings.core_loads)
            });
            summary.into_iter().chain(per_chiplet).collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
