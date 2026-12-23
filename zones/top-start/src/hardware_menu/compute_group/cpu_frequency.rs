use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, NodeValue,
    PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_figures},
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::cpu_clock_frequency::{CpuClock, CpuClockSource},
};
use sottomano_toml_config::Config;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{f64::Frequency, frequency::gigahertz},
};

use super::{
    chiplet_clock_table::per_core_clock_table, chiplet_live_state::CoreLoadsFromParent,
    cpu_clock_limits::causes_text,
};

const CPU_CLOCK_GLYPH: Phosphor = Phosphor::WaveSine(Weight::Regular);

pub struct PerCoreClocks {
    pub clock: CpuClock,
}

impl From<&CpuClock> for PerCoreClocks {
    fn from(clock: &CpuClock) -> Self {
        PerCoreClocks {
            clock: clock.clone(),
        }
    }
}

pub struct CpuFrequency {
    pub state: IndicatorState,
}

impl PanelNode for CpuFrequency {
    type Message = NodeStateMessage;
    type FromParent<'parent> = CoreLoadsFromParent<'parent>;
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
            cpu_clock: &'node LatestSourceValue<CpuClockSource>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(cpu_clock).view(config, |cpu_clock| match cpu_clock.average() {
                Some(average) => panel_figures(
                    &config.theme.font,
                    format!("{:.2}", average.into_format_args(gigahertz, Abbreviation)),
                )
                .into(),
                None => Space::new().into(),
            })
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(CPU_CLOCK_GLYPH).view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, from_parent.live.clock))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, from_parent.live.clock))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent.live.clock),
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
        NodeName::fixed(CpuClockSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let live = from_parent.live;
        let sections: Vec<Section> = {
            let summary = live.clock.section(|cpu_clock| {
                let frequency = |key, frequency: Option<Frequency>| {
                    frequency.map(|frequency| {
                        LabeledValue::new(key, Quantity::clock_gigahertz(frequency))
                    })
                };
                let shared_causes = cpu_clock.shared_causes();
                SectionBody::from(dictionary_table(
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
                ))
            });
            let per_core = live
                .clock
                .titled_section("Per-core clocks", |cpu_clock_value| {
                    let per_core = &PerCoreClocks::from(cpu_clock_value);
                    SectionBody {
                        caption: Caption::Captioned(
                            "Cap shows only where a core's ceiling differs from the shared cap; \
                             limit lists causes published for that core alone."
                                .into(),
                        ),
                        content: SectionContent::Table(per_core_clock_table(
                            &per_core.clock,
                            from_parent
                                .core_loads
                                .get()
                                .map_or(&[], |loads| loads.cores.as_slice()),
                            |group| live.title(group),
                        )),
                    }
                });
            vec![summary, per_core]
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
