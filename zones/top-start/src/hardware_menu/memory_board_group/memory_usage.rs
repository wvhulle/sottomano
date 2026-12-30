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
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    gauge::{Gauge, percent_fill, percent_text},
    indicator_alert::NodeAlert,
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, SectionNode,
        panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    notification_toasts::{
        ongoing_toast::{NotificationProgress, SeverityToast},
        toast_body::definition_list,
    },
    shell_theme::status_look::StatusLook,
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

use super::{MemoryBoardGroup, MemoryIndicatorMessage, MemoryInput};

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

fn usage_look(memory: &Memory, config: &Config) -> StatusLook {
    StatusLook {
        severity: Crossing::Above.severity(
            &percent_fill(memory.percent()),
            &config.panel_menus.hardware.memory.ram_used.converted(),
        ),
        ..StatusLook::default()
    }
}

pub struct MemoryUsage {
    pub state: ChildState,
    pub memory: LatestSourceValue<MemorySource>,
    pub memory_processes: LatestSourceValue<MemoryProcessesSource>,
    pub sections: BTreeMap<MemoryUsageSection, SectionNode<MemoryUsage>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MemoryUsageSection {
    Usage,
    Processes,
}

impl Default for MemoryUsage {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            memory: LatestSourceValue::default(),
            memory_processes: LatestSourceValue::default(),
            sections: BTreeMap::from([
                (
                    MemoryUsageSection::Usage,
                    SectionNode::<MemoryUsage>::listed(
                        MemorySource::NAME,
                        |node, _input, _config, _clock| node.memory.section(memory_section),
                    ),
                ),
                (
                    MemoryUsageSection::Processes,
                    SectionNode::<MemoryUsage>::listed(
                        MemoryProcessesSource::NAME,
                        |node, _input, config, _clock| {
                            node.memory_processes.section(|memory_processes| {
                                memory_processes_section(
                                    memory_processes,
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

impl Display for MemoryUsage {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(MemorySource::NAME)
    }
}

impl Index<MemoryUsageSection> for MemoryUsage {
    type Output = SectionNode<MemoryUsage>;

    fn index(&self, section: MemoryUsageSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for MemoryUsage {
    type ChildKey = MemoryUsageSection;
    type Child = SectionNode<MemoryUsage>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = MemoryInput<'parent>;
    type Message = MemoryIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = MemoryUsageSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<MemoryBoardGroup> for MemoryUsage {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Memory(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: MemoryInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, MemoryIndicatorMessage> {
        let look = match self.memory.get() {
            Some(memory) => usage_look(memory, config),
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
        clock: Clock,
    ) -> ControlledValue<'node, MemoryIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&self.memory).view(config, |memory| {
            Gauge::new(
                percent_fill(memory.percent()),
                self.state
                    .indicator()
                    .recovery
                    .shown_look(usage_look(memory, config), clock),
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        }))
    }

    fn update(
        &mut self,
        message: MemoryIndicatorMessage,
        input: MemoryInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<MemoryIndicatorMessage>> {
        match message {
            MemoryIndicatorMessage::Memory(delivery) => {
                self.memory.receive(delivery, clock);
                match self.memory.get() {
                    Some(memory) => self.state.raised(
                        memory_alert(
                            memory,
                            config.panel_menus.hardware.memory.ram_used,
                            config.calendar.locale,
                        ),
                        self.to_string(),
                        config,
                        clock,
                        input.group_state,
                    ),
                    None => NodeAction::None,
                }
            }
            MemoryIndicatorMessage::MemoryProcesses(delivery) => {
                self.memory_processes.receive(delivery, clock);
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
        let memory = || source_subscription(MemorySource).map(MemoryIndicatorMessage::Memory);
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Shown => memory(),
            Liveness::Open => Subscription::batch([
                memory(),
                source_subscription(MemoryProcessesSource)
                    .map(MemoryIndicatorMessage::MemoryProcesses),
            ]),
        }
    }
}
