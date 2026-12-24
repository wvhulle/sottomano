use iced::Task;
use sottomano_shell_themes::{theme_overrides::ThemeSetting, theme_store};
use sottomano_surfaces::background_runtime::{background_work::logged_failure_task, clock::Clock};
use sottomano_toml_config::Config;

use super::{AppearanceMessage, LayerAppearanceControls, PERCENT_PER_UNIT};
use crate::{
    group_indicators::{
        node_tree::{GroupState, NodeAction, PanelNode},
        slider_control::{Action as SliderAction, ControlMessage},
    },
    setting_rows::{
        setting_slider_row::{SettingSliderRow, SliderRowMessage},
        setting_switch_row::SwitchRowMessage,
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
        value: f32,
        lift: fn(SliderRowMessage) -> AppearanceMessage,
    ) -> NodeAction<AppearanceMessage> {
        NodeAction::Run(
            Task::future(theme_store::save_layer_overrides(
                self.layer,
                self.overrides,
            ))
            .map(move |store_outcome| {
                lift(SliderRowMessage::Control(ControlMessage::persisted(
                    value,
                    store_outcome,
                )))
            }),
        )
    }

    fn persist_overrides(&mut self) -> NodeAction<AppearanceMessage> {
        self.resample_sliders();
        NodeAction::Run(logged_failure_task(
            "layer overrides: save".to_owned(),
            theme_store::save_layer_overrides(self.layer, self.overrides),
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
                self.overrides.opacity = ThemeSetting::Overridden(value / PERCENT_PER_UNIT);
                self.persist_slider(value, AppearanceMessage::Opacity)
            }
            AppearanceMessage::CornerRadius(SliderRowMessage::Control(control)) => {
                let Some(value) = committed_value(&mut self.corner_radius, control) else {
                    return NodeAction::None;
                };
                self.overrides.corner_radius_px = ThemeSetting::Overridden(value);
                self.persist_slider(value, AppearanceMessage::CornerRadius)
            }
            AppearanceMessage::ShadowSoftness(SliderRowMessage::Control(control)) => {
                let Some(value) = committed_value(&mut self.shadow_softness, control) else {
                    return NodeAction::None;
                };
                self.overrides.shadow_softness_px = ThemeSetting::Overridden(value);
                self.persist_slider(value, AppearanceMessage::ShadowSoftness)
            }
            AppearanceMessage::ShadowOpacity(SliderRowMessage::Control(control)) => {
                let Some(value) = committed_value(&mut self.shadow_opacity, control) else {
                    return NodeAction::None;
                };
                self.overrides.shadow_opacity = ThemeSetting::Overridden(value / PERCENT_PER_UNIT);
                self.persist_slider(value, AppearanceMessage::ShadowOpacity)
            }
            AppearanceMessage::OutlineOpacity(SliderRowMessage::Control(control)) => {
                let Some(value) = committed_value(&mut self.outline_opacity, control) else {
                    return NodeAction::None;
                };
                self.overrides.outline_opacity = ThemeSetting::Overridden(value / PERCENT_PER_UNIT);
                self.persist_slider(value, AppearanceMessage::OutlineOpacity)
            }
            AppearanceMessage::Opacity(SliderRowMessage::ResetToTheme) => {
                self.overrides.opacity = ThemeSetting::FromTheme;
                self.persist_overrides()
            }
            AppearanceMessage::CornerRadius(SliderRowMessage::ResetToTheme) => {
                self.overrides.corner_radius_px = ThemeSetting::FromTheme;
                self.persist_overrides()
            }
            AppearanceMessage::ShadowSoftness(SliderRowMessage::ResetToTheme) => {
                self.overrides.shadow_softness_px = ThemeSetting::FromTheme;
                self.persist_overrides()
            }
            AppearanceMessage::ShadowOpacity(SliderRowMessage::ResetToTheme) => {
                self.overrides.shadow_opacity = ThemeSetting::FromTheme;
                self.persist_overrides()
            }
            AppearanceMessage::OutlineOpacity(SliderRowMessage::ResetToTheme) => {
                self.overrides.outline_opacity = ThemeSetting::FromTheme;
                self.persist_overrides()
            }
            AppearanceMessage::Blur(SwitchRowMessage::Pressed) => {
                self.overrides.backdrop_blur =
                    ThemeSetting::Overridden(self.resolved_look().backdrop_blur.toggled());
                self.persist_overrides()
            }
            AppearanceMessage::Shadow(SwitchRowMessage::Pressed) => {
                self.overrides.shadow_casting =
                    ThemeSetting::Overridden(self.resolved_look().frame.shadow_casting.toggled());
                self.persist_overrides()
            }
            AppearanceMessage::Outline(SwitchRowMessage::Pressed) => {
                self.overrides.outline_tracing =
                    ThemeSetting::Overridden(self.resolved_look().frame.outline_tracing.toggled());
                self.persist_overrides()
            }
            AppearanceMessage::Blur(SwitchRowMessage::ResetToTheme) => {
                self.overrides.backdrop_blur = ThemeSetting::FromTheme;
                self.persist_overrides()
            }
            AppearanceMessage::Shadow(SwitchRowMessage::ResetToTheme) => {
                self.overrides.shadow_casting = ThemeSetting::FromTheme;
                self.persist_overrides()
            }
            AppearanceMessage::Outline(SwitchRowMessage::ResetToTheme) => {
                self.overrides.outline_tracing = ThemeSetting::FromTheme;
                self.persist_overrides()
            }
            forwarded => self.forward_to_row(forwarded, config, clock, group_state),
        }
    }

    fn forward_to_row(
        &mut self,
        message: AppearanceMessage,
        config: &Config,
        clock: Clock,
        group_state: &GroupState,
    ) -> NodeAction<AppearanceMessage> {
        match message {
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
            AppearanceMessage::ThemeLookChanged { theme, theme_look } => {
                self.theme = theme;
                self.theme_look = theme_look;
                self.resample_sliders();
                NodeAction::None
            }
            AppearanceMessage::OverridesAdopted(overrides) => {
                self.overrides = overrides;
                self.resample_sliders();
                NodeAction::None
            }
        }
    }
}
