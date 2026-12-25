use std::{iter::once, num::NonZeroUsize};

use bytesize::ByteSize;
use chrono::Locale;
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{
    Alignment, Element, Subscription,
    widget::{Space, row},
};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, SectionTable, dictionary_table,
            shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_figures,
    },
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

pub struct SwapPaging {
    pub activity: LatestSourceValue<SwapActivitySource>,
    pub swapped_processes: LatestSourceValue<SwappedProcessesSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum SwapPagingMessage {
    Activity(Result<SwapActivity, <SwapActivitySource as Source>::SourceError>),
    SwappedProcesses(Result<SwappedProcesses, <SwappedProcessesSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for SwapPagingMessage {
    fn from(message: NodeStateMessage) -> Self {
        SwapPagingMessage::State(message)
    }
}

impl SwapPaging {
    #[must_use]
    pub fn presence(&self) -> Presence {
        match self.activity.get().map(|activity| &activity.swap) {
            Some(Swap::Configured { .. }) => Presence::Listed,
            Some(Swap::NotConfigured) | None => Presence::Unlisted,
        }
    }

    fn icon_view<'node>(&self, config: &Config, clock: Clock) -> Element<'node, SwapPagingMessage> {
        let look = match self.activity.get().and_then(swap_share) {
            Some(share)
                if share > Ratio::from(config.panel_menus.hardware.memory.ram_used.critical) =>
            {
                StatusLook {
                    severity: Severity::Warning,
                    ..StatusLook::default()
                }
            }
            Some(_) | None => StatusLook::default(),
        };
        let look = self.state.recovery.shown_look(look, clock);

        IconGlyph::from(Phosphor::ArrowsClockwise(Weight::Regular))
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value_view<'node>(&'node self, config: &'node Config) -> Element<'node, SwapPagingMessage> {
        NodeValue::from(&self.activity).view(config, |activity| {
            let label: Element<'node, SwapPagingMessage> =
                match paging_label(activity, config.calendar.locale) {
                    Some(label) => panel_figures(&config.theme.font, label).into(),
                    None => Space::new().into(),
                };
            let gauge: Element<'node, SwapPagingMessage> = match swap_share(activity) {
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
        })
    }
}

impl PanelNode for SwapPaging {
    type Message = SwapPagingMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, SwapPagingMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, clock))
                    .value(self.value_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, clock))
                .value(self.value_view(config))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn update(
        &mut self,
        message: SwapPagingMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<SwapPagingMessage> {
        match message {
            SwapPagingMessage::Activity(delivery) => {
                self.activity.receive(delivery, clock);
                let Some(activity) = self.activity.get() else {
                    return NodeAction::None;
                };
                self.state.raised(
                    &NodeAlert::from(match swap_share(activity) {
                        Some(share)
                            if share
                                > Ratio::from(
                                    config.panel_menus.hardware.memory.ram_used.critical,
                                ) =>
                        {
                            Severity::Warning
                        }
                        Some(_) | None => Severity::Normal,
                    }),
                    &self.name(),
                    config,
                    clock,
                    parent_state,
                )
            }
            SwapPagingMessage::SwappedProcesses(delivery) => {
                self.swapped_processes.receive(delivery, clock);
                NodeAction::None
            }
            SwapPagingMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<SwapPagingMessage> {
        let activity = || source_subscription(SwapActivitySource).map(SwapPagingMessage::Activity);
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Shown => activity(),
            Liveness::Open => Subscription::batch([
                activity(),
                source_subscription(SwappedProcessesSource)
                    .map(SwapPagingMessage::SwappedProcesses),
            ]),
        }
    }
}

impl CardedNode for SwapPaging {
    fn name(&self) -> NodeName {
        NodeName::fixed(SwapActivitySource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections: Vec<Section> = {
            once(self.activity.section(swap_activity_section))
                .chain(once(self.swapped_processes.section(|swapped_processes| {
                    swapped_processes_section(
                        swapped_processes,
                        config.hover_cards.maximum_table_rows,
                    )
                })))
                .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
