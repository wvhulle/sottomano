use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, NodeValue, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::themed_text::panel_figures,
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
    ComputeGroup, ComputeIndicatorMessage, ComputeInput, chiplet_clock_table::per_core_clock_table,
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
    pub state: ChildState,
    pub sections: BTreeMap<CpuFrequencySection, SectionNode<CpuFrequency>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CpuFrequencySection {
    Summary,
    PerCoreClocks,
}

impl Default for CpuFrequency {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    CpuFrequencySection::Summary,
                    SectionNode::<CpuFrequency>::listed(CpuClockSource::NAME, summary_section),
                ),
                (
                    CpuFrequencySection::PerCoreClocks,
                    SectionNode::<CpuFrequency>::listed("Per-core clocks", per_core_section),
                ),
            ]),
        }
    }
}

impl Display for CpuFrequency {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(CpuClockSource::NAME)
    }
}

fn summary_section(
    _node: &CpuFrequency,
    input: ComputeInput<'_>,
    _config: &Config,
    _clock: Clock,
) -> Section {
    let live = input.readings.live();
    live.clock.section(|cpu_clock| {
        let frequency = |key, frequency: Option<Frequency>| {
            frequency.map(|frequency| LabeledValue::new(key, Quantity::clock_gigahertz(frequency)))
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
                causes_text(&shared_causes).map(|text| LabeledValue::new("limited by", text)),
            ]
            .into_iter()
            .flatten(),
        ))
    })
}

fn per_core_section(
    _node: &CpuFrequency,
    input: ComputeInput<'_>,
    _config: &Config,
    _clock: Clock,
) -> Section {
    let live = input.readings.live();
    live.clock
        .titled_section("Per-core clocks", |cpu_clock_value| {
            let per_core = &PerCoreClocks::from(cpu_clock_value);
            SectionBody {
                caption: Caption::Captioned(
                    "Cap shows only where a core's ceiling differs from the shared cap; limit \
                     lists causes published for that core alone."
                        .into(),
                ),
                content: SectionContent::Table(per_core_clock_table(
                    &per_core.clock,
                    input
                        .readings
                        .core_loads
                        .get()
                        .map_or(&[], |loads| loads.cores.as_slice()),
                    |group| live.title(group),
                )),
            }
        })
}

impl Index<CpuFrequencySection> for CpuFrequency {
    type Output = SectionNode<CpuFrequency>;

    fn index(&self, section: CpuFrequencySection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CpuFrequency {
    type ChildKey = CpuFrequencySection;
    type Child = SectionNode<CpuFrequency>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ComputeInput<'parent>;
    type Message = ComputeIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = CpuFrequencySection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ComputeGroup> for CpuFrequency {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: ComputeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ComputeIndicatorMessage> {
        IconGlyph::from(CPU_CLOCK_GLYPH).view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: ComputeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ComputeIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&input.readings.cpu_clock).view(
            config,
            |cpu_clock| {
                match cpu_clock.average() {
                    Some(average) => panel_figures(
                        &config.theme.font,
                        format!("{:.2}", average.into_format_args(gigahertz, Abbreviation)),
                    )
                    .into(),
                    None => Space::new().into(),
                }
            },
        ))
    }
}
