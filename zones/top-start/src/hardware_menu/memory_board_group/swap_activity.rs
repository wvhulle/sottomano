use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    num::NonZeroUsize,
    ops::Index,
};

use bytesize::ByteSize;
use chrono::Locale;
use corredo::popovers::ControlledValue;
use iced::{
    Alignment, Element, Subscription,
    widget::{Space, row},
};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, Presence,
        SectionNode, panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, SectionTable, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::{status_look::StatusLook, themed_text::panel_figures},
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::swap_paging_activity::{
        Swap, SwapActivity, SwapActivitySource, SwappedProcesses, SwappedProcessesSource,
    },
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{
    f64::{InformationRate, Ratio},
    information_rate::byte_per_second,
    ratio::ratio,
};

use super::{MemoryBoardGroup, MemoryIndicatorMessage, MemoryInput};

const NOTICEABLE_PAGING: ByteSize = ByteSize::mib(1);

fn paging_rate(bytes_per_second: ByteSize) -> Quantity {
    Quantity::transfer_rate(InformationRate::new::<byte_per_second>(
        bytes_per_second.as_u64() as f64,
    ))
}

fn swap_share(activity: &SwapActivity) -> Option<Ratio> {
    match activity.swap {
        Swap::Configured { used, total } if total.as_u64() > 0 => Some(Ratio::new::<ratio>(
            used.as_u64() as f64 / total.as_u64() as f64,
        )),
        Swap::Configured { .. } | Swap::NotConfigured => None,
    }
}

fn swapped_process_table(
    swapped: &SwappedProcesses,
    maximum_table_rows: NonZeroUsize,
) -> SectionTable {
    dictionary_table(
        swapped.processes.iter().map(|process| {
            LabeledValue::new(process.name.clone(), Quantity::size(process.swapped))
        }),
    )
    .truncated_to(maximum_table_rows)
}

fn swapped_processes_section(
    swapped_processes: &SwappedProcesses,
    maximum_table_rows: NonZeroUsize,
) -> SectionBody {
    if swapped_processes.processes.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no processes in swap".into()),
        };
    }
    SectionBody {
        caption: Caption::Captioned(
            "Private memory of each process that sits in swap; swapped shared memory is not \
             counted."
                .into(),
        ),
        content: SectionContent::Table(swapped_process_table(
            swapped_processes,
            maximum_table_rows,
        )),
    }
}

fn paging_label(activity: &SwapActivity, locale: Locale) -> Option<String> {
    let (direction, busiest) = if activity.paged_in_per_second >= activity.paged_out_per_second {
        ("in", activity.paged_in_per_second)
    } else {
        ("out", activity.paged_out_per_second)
    };
    (busiest >= NOTICEABLE_PAGING).then(|| {
        format!(
            "{direction} {}",
            paging_rate(busiest).localized_text(locale)
        )
    })
}

fn swap_activity_section(activity: &SwapActivity) -> SectionBody {
    let occupancy_rows = match activity.swap {
        Swap::NotConfigured => vec![LabeledValue::new("Swap", "none")],
        Swap::Configured { used, total } => vec![
            LabeledValue::new("Used", Quantity::size(used)),
            LabeledValue::new("Total", Quantity::size(total)),
        ],
    };
    SectionBody::from(dictionary_table(occupancy_rows.into_iter().chain([
        LabeledValue::new("Swapped in", paging_rate(activity.paged_in_per_second)),
        LabeledValue::new("Swapped out", paging_rate(activity.paged_out_per_second)),
    ])))
}

fn swap_severity(activity: &SwapActivity, config: &Config) -> Severity {
    let critical_share = Ratio::from(config.panel_menus.hardware.memory.ram_used.critical);
    match swap_share(activity) {
        Some(share) if share > critical_share => Severity::Warning,
        Some(_) | None => Severity::Normal,
    }
}

pub struct SwapPaging {
    pub state: ChildState,
    pub activity: LatestSourceValue<SwapActivitySource>,
    pub swapped_processes: LatestSourceValue<SwappedProcessesSource>,
    pub sections: BTreeMap<SwapPagingSection, SectionNode<SwapPaging>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwapPagingSection {
    Activity,
    SwappedProcesses,
}

impl Default for SwapPaging {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            activity: LatestSourceValue::default(),
            swapped_processes: LatestSourceValue::default(),
            sections: BTreeMap::from([
                (
                    SwapPagingSection::Activity,
                    SectionNode::<SwapPaging>::listed(
                        SwapActivitySource::NAME,
                        |node, _input, _config, _clock| {
                            node.activity.section(swap_activity_section)
                        },
                    ),
                ),
                (
                    SwapPagingSection::SwappedProcesses,
                    SectionNode::<SwapPaging>::listed(
                        SwappedProcessesSource::NAME,
                        |node, _input, config, _clock| {
                            node.swapped_processes.section(|swapped_processes| {
                                swapped_processes_section(
                                    swapped_processes,
                                    config.hover_cards.maximum_table_rows,
                                )
                            })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for SwapPaging {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(SwapActivitySource::NAME)
    }
}

impl Index<SwapPagingSection> for SwapPaging {
    type Output = SectionNode<SwapPaging>;

    fn index(&self, section: SwapPagingSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for SwapPaging {
    type ChildKey = SwapPagingSection;
    type Child = SectionNode<SwapPaging>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = MemoryInput<'parent>;
    type Message = MemoryIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = SwapPagingSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<MemoryBoardGroup> for SwapPaging {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, _input: MemoryInput<'_>, _clock: Clock) -> Presence {
        match self.activity.get().map(|activity| &activity.swap) {
            Some(Swap::Configured { .. }) => Presence::Listed,
            Some(Swap::NotConfigured) | None => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::ArrowsClockwise(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: MemoryInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, MemoryIndicatorMessage> {
        let look = match self.activity.get() {
            Some(activity) => StatusLook {
                severity: swap_severity(activity, config),
                ..StatusLook::default()
            },
            None => StatusLook::default(),
        };
        let look = self.state.indicator().recovery.shown_look(look, clock);
        self.node_glyph()
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value<'node>(
        &'node self,
        _input: MemoryInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, MemoryIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&self.activity).view(config, |activity| {
            let label: Element<'node, MemoryIndicatorMessage> =
                match paging_label(activity, config.calendar.locale) {
                    Some(label) => panel_figures(&config.theme.font, label).into(),
                    None => Space::new().into(),
                };
            let gauge: Element<'node, MemoryIndicatorMessage> = match swap_share(activity) {
                Some(fill) => Gauge::new(
                    fill,
                    StatusLook::default(),
                    config.theme.font.icon_size_px,
                    config.theme.line_widths.fill_gauges,
                )
                .into(),
                None => Space::new().into(),
            };
            row![gauge, label]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into()
        }))
    }

    fn update(
        &mut self,
        message: MemoryIndicatorMessage,
        _input: MemoryInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<MemoryIndicatorMessage>> {
        match message {
            MemoryIndicatorMessage::SwapActivity(delivery) => {
                self.activity.receive(delivery, clock);
                match self.activity.get() {
                    Some(activity) => self.state.indicator_mut().observed(
                        swap_severity(activity, config),
                        config,
                        clock,
                    ),
                    None => NodeAction::None,
                }
            }
            MemoryIndicatorMessage::SwappedProcesses(delivery) => {
                self.swapped_processes.receive(delivery, clock);
                NodeAction::None
            }
            _ => NodeAction::None,
        }
    }

    fn subscription(
        &self,
        _input: MemoryInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<MemoryIndicatorMessage> {
        let activity =
            || source_subscription(SwapActivitySource).map(MemoryIndicatorMessage::SwapActivity);
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Shown => activity(),
            Liveness::Open => Subscription::batch([
                activity(),
                source_subscription(SwappedProcessesSource)
                    .map(MemoryIndicatorMessage::SwappedProcesses),
            ]),
        }
    }
}
