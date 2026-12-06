use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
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
    ComputeGroup, ComputeInteraction, ComputeMessage, chiplet_clock_table::ChipletClockTable,
    chiplet_live_state::ChipletLiveState, cpu_clock_limits::causes_text,
};
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{ErasedNode, Held, Indicator, PanelNode, Refresh, SharedSource},
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

const CPU_CLOCK_GLYPH: Phosphor = Phosphor::WaveSine(Weight::Regular);

fn frequency_text(frequency: Frequency) -> String {
    format!("{:.2}", frequency.into_format_args(gigahertz, Abbreviation))
}

pub(super) fn cpu_clock_hover_card(cpu_clock: &CpuClock) -> Vec<Section> {
    let frequency = |key, frequency: Option<Frequency>| {
        frequency.map(|frequency| LabeledValue::new(key, Quantity::clock_gigahertz(frequency)))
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
                causes_text(&shared_causes).map(|text| LabeledValue::new("limited by", text)),
            ]
            .into_iter()
            .flatten(),
        ),
    )]
}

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

pub struct CpuFrequency<'model> {
    pub compute: &'model ComputeGroup,
}

impl<'model> PanelNode<'model> for CpuFrequency<'model> {
    type Message = ComputeMessage;
    type Interaction = ComputeInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(CpuClock::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(CPU_CLOCK_GLYPH.into())
    }

    fn source(&self, _config: &Config) -> Subscription<ComputeMessage> {
        snapshot_subscription::<CpuClock>(()).map(ComputeMessage::CpuClock)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let compute = self.compute;
        let live = compute.live();
        compute
            .cpu_clock
            .sections_described_by(cpu_clock_hover_card)
            .into_iter()
            .chain(compute.cpu_clock.sections_described_by(|cpu_clock| {
                live.clock_sections(cpu_clock, &compute.core_loads)
            }))
            .map(ErasedNode::from)
            .chain([SharedSource::listed(CpuCoreLoads::NAME, || {
                snapshot_subscription::<CpuCoreLoads>(())
                    .map(ComputeMessage::CoreLoadsFetched)
                    .map(PanelMenusMessage::from)
            })])
            .collect()
    }
}

impl<'model> Indicator<'model> for CpuFrequency<'model> {
    type Reading = CpuClock;

    fn reading(&self) -> Held<'model, CpuClock> {
        Held::from(&self.compute.cpu_clock)
    }

    fn readout(
        &self,
        cpu_clock: &'model CpuClock,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match cpu_clock.average() {
                Some(average) => ReadoutLabel::Labeled(frequency_text(average)),
                None => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<ComputeMessage, ComputeInteraction> {
        Refresh::Fetch(first_delivery::<CpuClock>(()).map(ComputeMessage::CpuClock))
    }
}
