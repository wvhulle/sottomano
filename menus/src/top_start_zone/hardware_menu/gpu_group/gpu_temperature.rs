use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use maud::html;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    notification_toasts::ongoing_toast::SeverityToast,
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_text,
    },
};
use sottomano_system_readings::cpu_memory_compute::{
    pci_gpu_samples::{GpuTemperatureLimits, GpuTemperatureThreshold},
    temperature_thresholds::celsius_text,
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity},
};
use uom::si::f64::ThermodynamicTemperature;

use super::gpu_device_access::{GpuDevice, GpuDeviceAccess, GpuRowInput};
use crate::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode, Presence,
    },
};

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
        let alert = NodeAlert::from(self.status_look());
        let alert = match self.limits.target_max {
            GpuTemperatureThreshold::Reported(target) => {
                alert.warning_past(Crossing::AtOrAbove, &target, celsius)
            }
            GpuTemperatureThreshold::NotExposed => alert,
        };
        let alert = match self.limits.slowdown {
            GpuTemperatureThreshold::Reported(slowdown) => {
                alert.critical_past(Crossing::AtOrAbove, &slowdown, celsius)
            }
            GpuTemperatureThreshold::NotExposed => alert,
        };
        alert.with_state_toast(
            SeverityToast::new(Severity::Critical, "GPU overheating").with_body(html! { (label) }),
        )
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

    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Now",
            dictionary_table([LabeledValue::new(
                "GPU",
                Quantity::temperature(self.current),
            )]),
        )]
    }
}

pub struct GpuTemperature {
    pub state: IndicatorState,
}

impl GpuTemperature {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(GPU_TEMPERATURE_NAME)
    }

    pub fn presence(&self, device: &GpuDevice) -> Presence {
        match device.temperature_label() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    pub fn sections(&self, device: &GpuDevice) -> Vec<Section> {
        let GpuDeviceAccess::Readable { snapshot, .. } = &device.access else {
            return Vec::new();
        };
        match device.temperature_label() {
            Some(temperature_label) => snapshot.hover_card_with(temperature_label.hover_card()),
            None => Vec::new(),
        }
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        device: &GpuDevice,
    ) -> Element<'node, NodeStateMessage> {
        let look = match device.temperature_label() {
            Some(temperature_label) => temperature_label.status_look(),
            None => StatusLook::default(),
        };

        IconGlyph::from(Phosphor::ThermometerSimple(Weight::Regular))
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value_view<'node>(
        &self,
        config: &'node Config,
        device: &'node GpuDevice,
    ) -> Element<'node, NodeStateMessage> {
        device
            .snapshot_value()
            .unlisted_while_missing()
            .view(config, |_snapshot| match device.temperature_label() {
                Some(temperature_label) => {
                    panel_text(&config.theme.font, celsius_text(temperature_label.current)).into()
                }
                None => Space::new().into(),
            })
    }
}

impl PanelNode for GpuTemperature {
    type Message = NodeStateMessage;
    type Input<'input> = GpuRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: GpuRowInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, input.device))
                    .value(self.value_view(config, input.device))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config, input.device))
                .value(self.value_view(config, input.device))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.device),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message).into()
    }
}
