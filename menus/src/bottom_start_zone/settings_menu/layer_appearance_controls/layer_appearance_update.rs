use iced::Task;
use sottomano_surfaces::background_runtime::{background_work::logged_failure_task, clock::Clock};
use sottomano_toml_config::Config;

use super::{
    AppearanceMessage, LayerAppearanceControls,
    sqlite_layer_styles::{self, LayerStyleChange},
};
use crate::{
    bottom_start_zone::settings_menu::{
        setting_slider_row::{SettingSliderRow, SliderRowMessage},
        setting_switch_row::SwitchRowMessage,
    },
    group_indicators::{
        node_tree::{GroupState, NodeAction, PanelNode},
        slider_control::{Action as SliderAction, ControlMessage},
    },
};

fn committed_value(row: &mut SettingSliderRow, control: ControlMessage) -> Option<f32> {
    match row.slider.update(control) {
        SliderAction::Commit(value) => Some(value),
        SliderAction::None
        | SliderAction::Opened
        | SliderAction::Adjust(_)
        | SliderAction::Right => None,
    }
}

impl LayerAppearanceControls {
    fn persist_slider(
        &self,
        change: LayerStyleChange,
        value: f32,
        lift: fn(SliderRowMessage) -> AppearanceMessage,
    ) -> NodeAction<AppearanceMessage> {
        NodeAction::Run(
            Task::future(sqlite_layer_styles::save(self.layer, change)).map(move |store_outcome| {
                lift(SliderRowMessage::Control(ControlMessage::persisted(
                    value,
                    store_outcome,
                )))
            }),
        )
    }

    fn persist_switch(&self, change: LayerStyleChange) -> NodeAction<AppearanceMessage> {
        NodeAction::Run(logged_failure_task(
            "layer appearance: save".to_owned(),
            sqlite_layer_styles::save(self.layer, change),
        ))
    }

    pub fn update(
        &mut self,
        message: AppearanceMessage,
        config: &Config,
        clock: Clock,
        group_state: &GroupState,
    ) -> NodeAction<AppearanceMessage> {
        match message {
            AppearanceMessage::Opacity(SliderRowMessage::Control(control)) => {
                let Some(value) = committed_value(&mut self.opacity, control) else {
                    return NodeAction::None;
                };
                self.persist_slider(
                    LayerStyleChange::Opacity(value / 100.0),
                    value,
                    AppearanceMessage::Opacity,
                )
            }
            AppearanceMessage::CornerRadius(SliderRowMessage::Control(control)) => {
                let Some(value) = committed_value(&mut self.corner_radius, control) else {
                    return NodeAction::None;
                };
                self.persist_slider(
                    LayerStyleChange::CornerRadius(value),
                    value,
                    AppearanceMessage::CornerRadius,
                )
            }
            AppearanceMessage::ShadowSoftness(SliderRowMessage::Control(control)) => {
                let Some(value) = committed_value(&mut self.shadow_softness, control) else {
                    return NodeAction::None;
                };
                self.persist_slider(
                    LayerStyleChange::ShadowSoftness(value),
                    value,
                    AppearanceMessage::ShadowSoftness,
                )
            }
            AppearanceMessage::ShadowOpacity(SliderRowMessage::Control(control)) => {
                let Some(value) = committed_value(&mut self.shadow_opacity, control) else {
                    return NodeAction::None;
                };
                self.persist_slider(
                    LayerStyleChange::ShadowOpacity(value / 100.0),
                    value,
                    AppearanceMessage::ShadowOpacity,
                )
            }
            AppearanceMessage::OutlineOpacity(SliderRowMessage::Control(control)) => {
                let Some(value) = committed_value(&mut self.outline_opacity, control) else {
                    return NodeAction::None;
                };
                self.persist_slider(
                    LayerStyleChange::OutlineOpacity(value / 100.0),
                    value,
                    AppearanceMessage::OutlineOpacity,
                )
            }
            AppearanceMessage::Blur(SwitchRowMessage::Pressed) => {
                self.backdrop_blur = self.backdrop_blur.toggled();
                self.persist_switch(LayerStyleChange::Blur(self.backdrop_blur))
            }
            AppearanceMessage::Shadow(SwitchRowMessage::Pressed) => {
                self.shadow_casting = self.shadow_casting.toggled();
                self.persist_switch(LayerStyleChange::Shadow(self.shadow_casting))
            }
            AppearanceMessage::Outline(SwitchRowMessage::Pressed) => {
                self.outline_tracing = self.outline_tracing.toggled();
                self.persist_switch(LayerStyleChange::Outline(self.outline_tracing))
            }
            AppearanceMessage::Opacity(message) => self
                .opacity
                .update(message, config, clock, group_state)
                .map(AppearanceMessage::Opacity),
            AppearanceMessage::CornerRadius(message) => self
                .corner_radius
                .update(message, config, clock, group_state)
                .map(AppearanceMessage::CornerRadius),
            AppearanceMessage::ShadowSoftness(message) => self
                .shadow_softness
                .update(message, config, clock, group_state)
                .map(AppearanceMessage::ShadowSoftness),
            AppearanceMessage::ShadowOpacity(message) => self
                .shadow_opacity
                .update(message, config, clock, group_state)
                .map(AppearanceMessage::ShadowOpacity),
            AppearanceMessage::OutlineOpacity(message) => self
                .outline_opacity
                .update(message, config, clock, group_state)
                .map(AppearanceMessage::OutlineOpacity),
            AppearanceMessage::Blur(message) => self
                .blur
                .update(message, config, clock, group_state)
                .map(AppearanceMessage::Blur),
            AppearanceMessage::Shadow(message) => self
                .shadow
                .update(message, config, clock, group_state)
                .map(AppearanceMessage::Shadow),
            AppearanceMessage::Outline(message) => self
                .outline
                .update(message, config, clock, group_state)
                .map(AppearanceMessage::Outline),
            AppearanceMessage::Loaded(appearance) => {
                self.adopt_loaded(appearance);
                NodeAction::None
            }
            AppearanceMessage::Adopted(appearance) => {
                self.adopt_loaded(appearance);
                NodeAction::Run(logged_failure_task(
                    "layer appearance: save".to_owned(),
                    sqlite_layer_styles::save_appearance(self.layer, appearance),
                ))
            }
        }
    }
}
