use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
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
        hover_card_body::{Section, SectionBody, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::cpu_core_loads::{CpuUsage, CpuUsageSource},
};
use sottomano_toml_config::{
    Config,
    percentage::Percentage,
    severity::{Crossing, Severity, SeverityLimits},
};
use uom::si::f64::Ratio;

use super::{ComputeGroup, ComputeIndicatorMessage, ComputeInput};

pub(super) fn busy_level(busy: Ratio, cpu_load: SeverityLimits<Percentage>) -> Severity {
    Crossing::Above.severity(&busy, &cpu_load.converted())
}

pub struct CpuLoad {
    pub state: ChildState,
    pub usage: LatestSourceValue<CpuUsageSource>,
    pub sections: BTreeMap<CpuLoadSection, SectionNode<CpuLoad>>,
}

fn load_look(usage: &CpuUsage, config: &Config) -> StatusLook {
    StatusLook {
        severity: busy_level(usage.busy, config.panel_menus.hardware.compute.cpu_load),
        ..StatusLook::default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CpuLoadSection {
    Usage,
}

impl Default for CpuLoad {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            usage: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                CpuLoadSection::Usage,
                SectionNode::<CpuLoad>::listed(CpuUsageSource::NAME, CpuLoad::usage_section),
            )]),
        }
    }
}

impl Display for CpuLoad {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(CpuUsageSource::NAME)
    }
}

impl CpuLoad {
    fn usage_section(&self, _input: ComputeInput<'_>, _config: &Config, _clock: Clock) -> Section {
        self.usage.section(|usage| {
            SectionBody::from(dictionary_table([LabeledValue::new(
                "CPU load",
                Quantity::share(usage.busy),
            )]))
        })
    }
}

impl Index<CpuLoadSection> for CpuLoad {
    type Output = SectionNode<CpuLoad>;

    fn index(&self, section: CpuLoadSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CpuLoad {
    type ChildKey = CpuLoadSection;
    type Child = SectionNode<CpuLoad>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ComputeInput<'parent>;
    type Message = ComputeIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = CpuLoadSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ComputeGroup> for CpuLoad {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Cpu(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: ComputeInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, ComputeIndicatorMessage> {
        let look = match self.usage.get() {
            Some(usage) => load_look(usage, config),
            None => StatusLook::default(),
        };
        let look = self.state.indicator().recovery.shown_look(look, clock);
        self.node_glyph()
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value<'node>(
        &'node self,
        _input: ComputeInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, ComputeIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&self.usage).view(config, |usage| {
            Gauge::new(
                usage.busy,
                self.state
                    .indicator()
                    .recovery
                    .shown_look(load_look(usage, config), clock),
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        }))
    }

    fn update(
        &mut self,
        message: ComputeIndicatorMessage,
        _input: ComputeInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ComputeIndicatorMessage>> {
        let ComputeIndicatorMessage::Usage(delivery) = message else {
            return NodeAction::None;
        };
        self.usage.receive(delivery, clock);
        match self.usage.get() {
            Some(usage) => {
                let severity = load_look(usage, config).severity;
                self.state.indicator_mut().observed(severity, config, clock)
            }
            None => NodeAction::None,
        }
    }

    fn subscription(
        &self,
        _input: ComputeInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<ComputeIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => {
                source_subscription(CpuUsageSource).map(ComputeIndicatorMessage::Usage)
            }
        }
    }
}

#[cfg(test)]
mod busy_level_tests {
    use sottomano_toml_config::{
        percentage::Percentage,
        severity::{Severity, SeverityLimits},
    };
    use uom::si::f64::Ratio;

    use super::busy_level;

    #[test]
    fn configured_limits_decide_the_level() {
        let limits = SeverityLimits {
            warning: Percentage::known(20),
            critical: Percentage::known(40),
        };
        let level_at = |busy| busy_level(Ratio::from(Percentage::known(busy)), limits);
        assert_eq!(level_at(20), Severity::Normal);
        assert_eq!(level_at(21), Severity::Warning);
        assert_eq!(level_at(41), Severity::Critical);
    }
}
