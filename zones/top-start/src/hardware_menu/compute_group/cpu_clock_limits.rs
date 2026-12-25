use std::cmp::Reverse;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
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
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_text,
    },
};
use sottomano_system_readings::cpu_memory_compute::{
    cpu_clock_frequency::{ClockLimitKind, CpuClock, CpuClockSource},
    kernel_frequency_limit_causes::FrequencyLimitCause,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::core_grid_sections::cpu_ranges;

pub(super) fn cause_text(cause: FrequencyLimitCause) -> String {
    match cause {
        FrequencyLimitCause::BoostDisabled => "boost off".to_owned(),
        FrequencyLimitCause::PolicyCap => "policy cap".to_owned(),
        FrequencyLimitCause::KernelThermalCooling { level, deepest } => {
            format!("kernel cooling {level}/{deepest}")
        }
    }
}

pub(super) fn cause_level(cause: FrequencyLimitCause) -> Severity {
    match cause {
        FrequencyLimitCause::KernelThermalCooling { .. } => Severity::Critical,
        FrequencyLimitCause::BoostDisabled | FrequencyLimitCause::PolicyCap => Severity::Warning,
    }
}

pub(super) fn causes_text(causes: &[FrequencyLimitCause]) -> Option<String> {
    (!causes.is_empty()).then(|| {
        causes
            .iter()
            .map(|cause| cause_text(*cause))
            .collect::<Vec<_>>()
            .join(", ")
    })
}

struct CauseSpread {
    cause: FrequencyLimitCause,
    cpus: Vec<u32>,
}

fn cause_spreads(clock: &CpuClock) -> Vec<CauseSpread> {
    let mut spreads = clock
        .limit_causes
        .iter()
        .flat_map(|core| core.causes.iter().map(|cause| (core.core, *cause)))
        .fold(Vec::<CauseSpread>::new(), |mut spreads, (cpu, cause)| {
            match spreads.iter_mut().find(|spread| spread.cause == cause) {
                Some(spread) => spread.cpus.push(cpu),
                None => spreads.push(CauseSpread {
                    cause,
                    cpus: vec![cpu],
                }),
            }
            spreads
        });
    spreads.sort_by_key(|spread| Reverse(cause_level(spread.cause)));
    spreads
}

pub const CPU_CLOCK_LIMITS_NAME: &str = "CPU clock limits";

pub struct CpuClockLimits {
    pub state: IndicatorState,
}

impl CpuClockLimits {
    pub fn limits_alert(cpu_clock: &CpuClock) -> NodeAlert<NodeStateMessage> {
        NodeAlert::from(match cpu_clock.limit_kind() {
            ClockLimitKind::Thermal => Severity::Critical,
            ClockLimitKind::NonThermal => Severity::Warning,
        })
    }
}

impl PanelNode for CpuClockLimits {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<CpuClockSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            cpu_clock: &'node LatestSourceValue<CpuClockSource>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(cpu_clock).view(config, |cpu_clock| {
                let spreads = cause_spreads(cpu_clock);
                match spreads.first() {
                    Some(most_severe) => panel_text(
                        &config.theme.font,
                        match spreads.len() - 1 {
                            0 => cause_text(most_severe.cause),
                            others => format!("{} +{others}", cause_text(most_severe.cause)),
                        },
                    )
                    .into(),
                    None => Space::new().into(),
                }
            })
        }

        fn icon_view<'node>(
            config: &Config,
            cpu_clock: &LatestSourceValue<CpuClockSource>,
            state: &IndicatorState,
            clock: Clock,
        ) -> Element<'node, NodeStateMessage> {
            let look = match cpu_clock.get() {
                Some(cpu_clock) if cpu_clock.limited_cores() > 0 => StatusLook {
                    severity: match cpu_clock.limit_kind() {
                        ClockLimitKind::Thermal => Severity::Critical,
                        ClockLimitKind::NonThermal => Severity::Warning,
                    },
                    ..StatusLook::default()
                },
                Some(_) | None => StatusLook::default(),
            };
            let look = state.recovery.shown_look(look, clock);

            IconGlyph::from(Phosphor::Gauge(Weight::Regular))
                .view(config.theme.font.icon_size_px, look.glyph_color())
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, from_parent, &self.state, clock))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                PanelItem::new(icon_view(config, from_parent, &self.state, clock))
                    .value(value_view(config, from_parent))
                    .view(&self.state, parent_state, config)
            }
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

impl CardedNode for CpuClockLimits {
    fn name(&self) -> NodeName {
        NodeName::fixed(CPU_CLOCK_LIMITS_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let cpu_clock = from_parent;
        let sections = {
            cpu_clock.section(|cpu_clock| {
                let spreads = cause_spreads(cpu_clock);
                if spreads.is_empty() {
                    return SectionBody {
                        caption: Caption::Uncaptioned,
                        content: SectionContent::Paragraph("no clock limits published".into()),
                    };
                }
                SectionBody::from(dictionary_table(spreads.iter().map(|spread| {
                    let spread_text = if spread.cpus.len() == cpu_clock.limit_causes.len() {
                        "all CPUs".to_owned()
                    } else {
                        format!("CPUs {}", cpu_ranges(spread.cpus.iter().copied()))
                    };
                    LabeledValue::new(cause_text(spread.cause), spread_text)
                        .level(cause_level(spread.cause))
                })))
            })
        };
        self.gestures(config, from_parent).hover_card([sections])
    }
}
