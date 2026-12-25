use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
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

pub(super) const CPU_LOAD_GLYPH: Phosphor = Phosphor::Cpu(Weight::Regular);

pub(super) fn busy_level(busy: Ratio, cpu_load: SeverityLimits<Percentage>) -> Severity {
    Crossing::Above.severity(&busy, &cpu_load.converted())
}

pub struct CpuLoad {
    pub usage: LatestSourceValue<CpuUsageSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum CpuLoadMessage {
    Usage(Result<CpuUsage, <CpuUsageSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CpuLoadMessage {
    fn from(message: NodeStateMessage) -> Self {
        CpuLoadMessage::State(message)
    }
}

impl CpuLoad {
    fn icon_view<'node>(&self, config: &Config, clock: Clock) -> Element<'node, CpuLoadMessage> {
        let look = match self.usage.get() {
            Some(usage) => StatusLook {
                severity: busy_level(usage.busy, config.panel_menus.hardware.compute.cpu_load),
                ..StatusLook::default()
            },
            None => StatusLook::default(),
        };
        let look = self.state.recovery.shown_look(look, clock);

        IconGlyph::from(CPU_LOAD_GLYPH).view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, CpuLoadMessage> {
        NodeValue::from(&self.usage).view(config, move |usage| {
            Gauge::new(
                usage.busy,
                self.state.recovery.shown_look(
                    StatusLook {
                        severity: busy_level(
                            usage.busy,
                            config.panel_menus.hardware.compute.cpu_load,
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

impl PanelNode for CpuLoad {
    type Message = CpuLoadMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        (): Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CpuLoadMessage> {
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
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, clock),
        }
    }

    fn update(
        &mut self,
        message: CpuLoadMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CpuLoadMessage> {
        match message {
            CpuLoadMessage::Usage(delivery) => {
                self.usage.receive(delivery, clock);
                let Some(usage) = self.usage.get() else {
                    return NodeAction::None;
                };
                self.state.raised(
                    &NodeAlert::from(busy_level(
                        usage.busy,
                        config.panel_menus.hardware.compute.cpu_load,
                    )),
                    &self.name(),
                    config,
                    clock,
                    parent_state,
                )
            }
            CpuLoadMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<CpuLoadMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Shown | Liveness::Open => {
                source_subscription(CpuUsageSource).map(CpuLoadMessage::Usage)
            }
        }
    }
}

impl CardedNode for CpuLoad {
    fn name(&self) -> NodeName {
        NodeName::fixed(CpuUsageSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        (): Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let usage_section = self.usage.section(|usage| {
            SectionBody::from(dictionary_table([LabeledValue::new(
                "CPU load",
                Quantity::share(usage.busy),
            )]))
        });
        self.gestures(config, ()).hover_card(vec![usage_section])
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
