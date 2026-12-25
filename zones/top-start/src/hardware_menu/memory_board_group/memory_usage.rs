use std::{iter::once, num::NonZeroUsize};

use bytesize::ByteSize;
use chrono::Locale;
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    gauge::{Gauge, percent_fill, percent_text},
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode, ToastingState,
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
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    notification_toasts::{
        ongoing_toast::{NotificationProgress, SeverityToast},
        toast_body::definition_list,
    },
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::memory_usage::{
        Memory, MemoryProcesses, MemoryProcessesSource, MemorySource,
    },
};
use sottomano_toml_config::{
    Config,
    percentage::Percentage,
    severity::{Crossing, Severity, SeverityLimits},
};

fn memory_processes_section(
    memory_processes: &MemoryProcesses,
    maximum_table_rows: NonZeroUsize,
) -> SectionBody {
    if memory_processes.processes.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no processes listed".into()),
        };
    }
    SectionBody::from(
        dictionary_table(memory_processes.processes.iter().map(|process| {
            LabeledValue::new(process.name.clone(), Quantity::size(process.resident))
        }))
        .truncated_to(maximum_table_rows),
    )
}

fn memory_alert<Message>(
    memory: &Memory,
    ram_used: SeverityLimits<Percentage>,
    locale: Locale,
) -> NodeAlert<Message> {
    let fill = percent_fill(memory.percent());
    let available_bytes = memory
        .total
        .as_u64()
        .checked_sub(memory.used.as_u64())
        .expect("used memory is derived as MemTotal minus MemAvailable");
    let toast_body = definition_list([
        ("Used", Quantity::size(memory.used).localized_text(locale)),
        (
            "Available",
            Quantity::size(ByteSize::b(available_bytes)).localized_text(locale),
        ),
    ]);
    NodeAlert::crossing(
        Crossing::Above,
        &fill,
        &ram_used.converted(),
        |share| percent_text(*share),
        SeverityToast::new(Severity::Critical, "RAM almost full")
            .with_body(toast_body)
            .with_progress(NotificationProgress::Measured(fill)),
    )
}

fn memory_section(memory: &Memory) -> SectionBody {
    SectionBody::from(dictionary_table([
        LabeledValue::new("RAM used", Quantity::share(percent_fill(memory.percent()))),
        LabeledValue::new("Used", Quantity::size(memory.used)),
        LabeledValue::new("Total", Quantity::size(memory.total)),
    ]))
}

pub struct MemoryUsage {
    pub memory: LatestSourceValue<MemorySource>,
    pub memory_processes: LatestSourceValue<MemoryProcessesSource>,
    pub state: ToastingState,
}

#[derive(Debug, Clone)]
pub enum MemoryUsageMessage {
    Memory(Result<Memory, <MemorySource as Source>::SourceError>),
    MemoryProcesses(Result<MemoryProcesses, <MemoryProcessesSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for MemoryUsageMessage {
    fn from(message: NodeStateMessage) -> Self {
        MemoryUsageMessage::State(message)
    }
}

impl MemoryUsage {
    fn icon_view<'node>(
        &self,
        config: &Config,
        clock: Clock,
    ) -> Element<'node, MemoryUsageMessage> {
        let look = match self.memory.get() {
            Some(memory) => StatusLook {
                severity: Crossing::Above.severity(
                    &percent_fill(memory.percent()),
                    &config.panel_menus.hardware.memory.ram_used.converted(),
                ),
                ..StatusLook::default()
            },
            None => StatusLook::default(),
        };
        let look = self.state.indicator.recovery.shown_look(look, clock);

        IconGlyph::from(Phosphor::Memory(Weight::Regular))
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    #[must_use]
    pub fn value_view<'node, Message: 'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Message> {
        NodeValue::from(&self.memory).view(config, move |memory| {
            Gauge::new(
                percent_fill(memory.percent()),
                self.state.indicator.recovery.shown_look(
                    StatusLook {
                        severity: Crossing::Above.severity(
                            &percent_fill(memory.percent()),
                            &config.panel_menus.hardware.memory.ram_used.converted(),
                        ),
                        ..StatusLook::default()
                    },
                    clock,
                ),
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        })
    }
}

impl PanelNode for MemoryUsage {
    type Message = MemoryUsageMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, MemoryUsageMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, clock))
                    .value(self.value_view(config, clock))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, clock))
                .value(self.value_view(config, clock))
                .view(&self.state.indicator, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, clock),
        }
    }

    fn update(
        &mut self,
        message: MemoryUsageMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<MemoryUsageMessage> {
        match message {
            MemoryUsageMessage::Memory(delivery) => {
                self.memory.receive(delivery, clock);
                let Some(memory) = self.memory.get() else {
                    return NodeAction::None;
                };
                self.state.raised(
                    &memory_alert(
                        memory,
                        config.panel_menus.hardware.memory.ram_used,
                        config.calendar.locale,
                    ),
                    &self.name(),
                    config,
                    clock,
                    parent_state,
                )
            }
            MemoryUsageMessage::MemoryProcesses(delivery) => {
                self.memory_processes.receive(delivery, clock);
                NodeAction::None
            }
            MemoryUsageMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<MemoryUsageMessage> {
        let memory = || source_subscription(MemorySource).map(MemoryUsageMessage::Memory);
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Shown => memory(),
            Liveness::Open => Subscription::batch([
                memory(),
                source_subscription(MemoryProcessesSource).map(MemoryUsageMessage::MemoryProcesses),
            ]),
        }
    }
}

impl CardedNode for MemoryUsage {
    fn name(&self) -> NodeName {
        NodeName::fixed(MemorySource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections: Vec<Section> = {
            once(self.memory.section(memory_section))
                .chain(once(self.memory_processes.section(|memory_processes| {
                    memory_processes_section(
                        memory_processes,
                        config.hover_cards.maximum_table_rows,
                    )
                })))
                .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
