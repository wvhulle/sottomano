use std::collections::HashMap;

use iced::{Element, Subscription};
use sottomano_compositor_model::compositor_output_facts::OutputInfo;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::{LabeledValue, ValueCell},
    },
};
use sottomano_system_readings::screen_brightness_color::clightd_backlight::{
    Backlight, BacklightKind,
};
use sottomano_toml_config::Config;

use super::{
    MonitorBusRequest, MonitorGroup, MonitorInteraction, MonitorSource,
    output_details::ConnectedOutput,
};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
        slider_control::SliderControl,
    },
    panel_menus::{display_menu::monitor_group::MonitorGroupNode, menu_routing::PanelMenusMessage},
};

pub fn face(backlight: &Backlight) -> Phosphor {
    match backlight.kind {
        BacklightKind::Internal => Phosphor::Laptop(Weight::Regular),
        BacklightKind::External => Phosphor::Desktop(Weight::Regular),
    }
}

pub fn hover_card(
    backlight: &Backlight,
    brightness: ValueCell,
    output: Option<&ConnectedOutput>,
) -> Vec<Section> {
    let kind = match backlight.kind {
        BacklightKind::Internal => "Internal",
        BacklightKind::External => "External (DDC)",
    };
    let display_entries = [
        LabeledValue::new("Display", backlight.serial.as_str()),
        LabeledValue::new("Type", kind),
        LabeledValue::new("Brightness", brightness),
    ];
    let output_entries = output.into_iter().flat_map(ConnectedOutput::entries);
    vec![
        Section::new(
            "Display",
            dictionary_table(display_entries.into_iter().chain(output_entries)),
        ),
        Section::hardware_identity(output.iter().flat_map(|output| output.hardware_entries())),
    ]
}

impl MonitorGroup {
    pub(super) fn backlight_rows<'view>(
        &'view self,
        config: &'view Config,
        outputs: &'view HashMap<String, OutputInfo>,
    ) -> Vec<GroupIndicator<'view>> {
        self.sliders
            .iter()
            .map(|(backlight_serial, slider)| {
                let message_serial = backlight_serial.clone();
                GroupIndicator::slider(slider, config, move |control_message| {
                    MonitorInteraction::Backlight(message_serial.clone(), control_message)
                })
                .with_hover_card(Box::new(move |_| {
                    self.backlight_hover_card(backlight_serial, slider, outputs)
                }))
                .refreshed_by(MonitorInteraction::OnBuses(
                    MonitorBusRequest::Refresh(MonitorSource::Backlights),
                ))
            })
            .collect()
    }

    fn backlight_hover_card(
        &self,
        serial: &str,
        brightness_slider: &SliderControl,
        outputs: &HashMap<String, OutputInfo>,
    ) -> Vec<Section> {
        let Some(backlight) = self.backlights.get().and_then(|backlights| {
            backlights
                .iter()
                .find(|known_backlight| known_backlight.serial == serial)
        }) else {
            return Vec::new();
        };
        self.backlights.hover_card_with(hover_card(
            backlight,
            brightness_slider.readout_cell(),
            ConnectedOutput::driving(backlight, outputs).as_ref(),
        ))
    }
}

pub struct BacklightRow<'model> {
    pub group: MonitorGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for BacklightRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
