use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use maud::html;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode, ToastingState,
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
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    notification_toasts::ongoing_toast::SeverityToast,
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::cpu_memory_compute::{
    pci_gpu_samples::{GpuTemperatureLimits, GpuTemperatureReading, GpuTemperatureThreshold},
    temperature_thresholds::celsius_text,
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity},
};
use uom::si::f64::ThermodynamicTemperature;

use super::gpu_device_access::GpuDevice;

pub const GPU_TEMPERATURE_NAME: &str = "GPU temperature";

#[derive(Clone, Copy)]
pub struct GpuTemperatureLabel {
    pub current: ThermodynamicTemperature,
    pub limits: GpuTemperatureLimits,
}

impl GpuTemperatureLabel {
    #[must_use]
    pub fn alert<Message>(self) -> NodeAlert<Message> {
        let label = celsius_text(self.current);
        let celsius = |limit: &ThermodynamicTemperature| celsius_text(*limit);
        let alert = NodeAlert::new(
            self.status_look(),
            SeverityToast::new(Severity::Critical, "GPU overheating").with_body(html! { (label) }),
        );
        let alert = match self.limits.target_max {
            GpuTemperatureThreshold::Reported(target) => {
                alert.warning_past(Crossing::AtOrAbove, &target, celsius)
            }
            GpuTemperatureThreshold::NotExposed => alert,
        };
        match self.limits.slowdown {
            GpuTemperatureThreshold::Reported(slowdown) => {
                alert.critical_past(Crossing::AtOrAbove, &slowdown, celsius)
            }
            GpuTemperatureThreshold::NotExposed => alert,
        }
    }

    fn status_look(&self) -> StatusLook {
        let reached = |threshold: GpuTemperatureThreshold| matches!(threshold, GpuTemperatureThreshold::Reported(limit) if Crossing::AtOrAbove.past(&self.current, &limit));
        if reached(self.limits.slowdown) {
            StatusLook {
                severity: Severity::Critical,
                ..StatusLook::default()
            }
        } else if reached(self.limits.target_max) {
            StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            }
        } else {
            StatusLook::default()
        }
    }
}

impl From<&GpuTemperatureLabel> for SectionBody {
    fn from(gpu_temperature_label: &GpuTemperatureLabel) -> Self {
        SectionBody::from(dictionary_table([LabeledValue::new(
            "GPU",
            Quantity::temperature(gpu_temperature_label.current),
        )]))
    }
}

pub struct GpuTemperature {
    pub state: ToastingState,
}

impl PanelNode for GpuTemperature {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent GpuDevice;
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
            device: &'node GpuDevice,
        ) -> Element<'node, NodeStateMessage> {
            device
                .snapshot_value()
                .unlisted_while_missing()
                .view(config, |_snapshot| match device.temperature_label() {
                    Some(temperature_label) => {
                        panel_figures(&config.theme.font, celsius_text(temperature_label.current))
                            .into()
                    }
                    None => Space::new().into(),
                })
        }

        fn icon_view<'node>(
            config: &Config,
            device: &GpuDevice,
            state: &IndicatorState,
            clock: Clock,
        ) -> Element<'node, NodeStateMessage> {
            let look = match device.temperature_label() {
                Some(temperature_label) => temperature_label.status_look(),
                None => StatusLook::default(),
            };
            let look = state.recovery.shown_look(look, clock);

            IconGlyph::from(Phosphor::ThermometerSimple(Weight::Regular))
                .view(config.theme.font.icon_size_px, look.glyph_color())
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| {
                        icon_view(config, from_parent, &self.state.indicator, clock)
                    })
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                PanelItem::new(icon_view(config, from_parent, &self.state.indicator, clock))
                    .value(value_view(config, from_parent))
                    .view(&self.state.indicator, parent_state, config)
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

impl CardedNode for GpuTemperature {
    fn name(&self) -> NodeName {
        NodeName::fixed(GPU_TEMPERATURE_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let device = from_parent;
        let sections = [
            device.snapshot_section(|gpu_snapshot| match gpu_snapshot.temperature {
                GpuTemperatureReading::Measured(current) => {
                    SectionBody::from(&GpuTemperatureLabel {
                        current,
                        limits: device.model.temperature_limits,
                    })
                }
                GpuTemperatureReading::NoSensor => SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Paragraph("the GPU has no temperature sensor".into()),
                },
            }),
        ];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
