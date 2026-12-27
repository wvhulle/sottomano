use iced::Task;
use sottomano_shell_themes::{theme_overrides::ThemeSetting, theme_store};
use sottomano_surfaces::{
    background_runtime::background_work::logged_failure_task,
    indicator_keys::layer_appearance_indicators::LayerIndicatorKey,
};

use super::{AppearanceMessage, LayerAppearanceControls, PERCENT_PER_UNIT};
use crate::{
    group_indicators::{
        node_tree::{KeyedChildEvent, NodeAction},
        slider_control::{Action as SliderAction, ControlMessage},
    },
    setting_indicators::{SettingMessage, controlled_setting},
};

impl LayerAppearanceControls {
    pub fn adopt(&mut self, message: AppearanceMessage) {
        match message {
            AppearanceMessage::ThemeLookChanged { theme, theme_look } => {
                self.theme = theme;
                self.theme_look = theme_look;
            }
            AppearanceMessage::OverridesAdopted(overrides) => self.overrides = overrides,
        }
        self.resample_sliders();
    }

    pub fn update<Key: From<LayerIndicatorKey> + Send + 'static>(
        &mut self,
        key: LayerIndicatorKey,
        message: SettingMessage,
    ) -> NodeAction<KeyedChildEvent<Key, SettingMessage>> {
        match message {
            SettingMessage::Pressed => self.toggle(key),
            SettingMessage::ResetToTheme => self.reset_to_theme(key),
            SettingMessage::Controlled(control) => self.control_slider(key, control),
        }
    }

    fn persist_overrides<Message: Send + 'static>(&mut self) -> NodeAction<Message> {
        self.resample_sliders();
        NodeAction::Run(logged_failure_task(
            "layer overrides: save".to_owned(),
            theme_store::save_layer_overrides(self.layer, self.overrides),
        ))
    }

    fn toggle<Message: Send + 'static>(&mut self, key: LayerIndicatorKey) -> NodeAction<Message> {
        let look = self.resolved_look();
        match key {
            LayerIndicatorKey::BlurBackground => {
                self.overrides.backdrop_blur =
                    ThemeSetting::Overridden(look.backdrop_blur.toggled());
            }
            LayerIndicatorKey::DropShadow => {
                self.overrides.shadow_casting =
                    ThemeSetting::Overridden(look.frame.shadow_casting.toggled());
            }
            LayerIndicatorKey::Outline => {
                self.overrides.outline_tracing =
                    ThemeSetting::Overridden(look.frame.outline_tracing.toggled());
            }
            LayerIndicatorKey::Opacity
            | LayerIndicatorKey::CornerRadius
            | LayerIndicatorKey::ShadowSoftness
            | LayerIndicatorKey::ShadowOpacity
            | LayerIndicatorKey::OutlineOpacity => return NodeAction::None,
        }
        self.persist_overrides()
    }

    fn reset_to_theme<Message: Send + 'static>(
        &mut self,
        key: LayerIndicatorKey,
    ) -> NodeAction<Message> {
        match key {
            LayerIndicatorKey::Opacity => self.overrides.opacity = ThemeSetting::FromTheme,
            LayerIndicatorKey::CornerRadius => {
                self.overrides.corner_radius_px = ThemeSetting::FromTheme;
            }
            LayerIndicatorKey::ShadowSoftness => {
                self.overrides.shadow_softness_px = ThemeSetting::FromTheme;
            }
            LayerIndicatorKey::ShadowOpacity => {
                self.overrides.shadow_opacity = ThemeSetting::FromTheme;
            }
            LayerIndicatorKey::OutlineOpacity => {
                self.overrides.outline_opacity = ThemeSetting::FromTheme;
            }
            LayerIndicatorKey::BlurBackground => {
                self.overrides.backdrop_blur = ThemeSetting::FromTheme;
            }
            LayerIndicatorKey::DropShadow => {
                self.overrides.shadow_casting = ThemeSetting::FromTheme;
            }
            LayerIndicatorKey::Outline => self.overrides.outline_tracing = ThemeSetting::FromTheme,
        }
        self.persist_overrides()
    }

    fn control_slider<Key: From<LayerIndicatorKey> + Send + 'static>(
        &mut self,
        key: LayerIndicatorKey,
        control: ControlMessage,
    ) -> NodeAction<KeyedChildEvent<Key, SettingMessage>> {
        let slider = match key {
            LayerIndicatorKey::Opacity => &mut self.opacity,
            LayerIndicatorKey::CornerRadius => &mut self.corner_radius,
            LayerIndicatorKey::ShadowSoftness => &mut self.shadow_softness,
            LayerIndicatorKey::ShadowOpacity => &mut self.shadow_opacity,
            LayerIndicatorKey::OutlineOpacity => &mut self.outline_opacity,
            LayerIndicatorKey::BlurBackground
            | LayerIndicatorKey::DropShadow
            | LayerIndicatorKey::Outline => return NodeAction::None,
        };
        let SliderAction::Commit(value) = slider.update(control) else {
            return NodeAction::None;
        };
        match key {
            LayerIndicatorKey::Opacity => {
                self.overrides.opacity = ThemeSetting::Overridden(value / PERCENT_PER_UNIT);
            }
            LayerIndicatorKey::CornerRadius => {
                self.overrides.corner_radius_px = ThemeSetting::Overridden(value);
            }
            LayerIndicatorKey::ShadowSoftness => {
                self.overrides.shadow_softness_px = ThemeSetting::Overridden(value);
            }
            LayerIndicatorKey::ShadowOpacity => {
                self.overrides.shadow_opacity = ThemeSetting::Overridden(value / PERCENT_PER_UNIT);
            }
            LayerIndicatorKey::OutlineOpacity => {
                self.overrides.outline_opacity = ThemeSetting::Overridden(value / PERCENT_PER_UNIT);
            }
            LayerIndicatorKey::BlurBackground
            | LayerIndicatorKey::DropShadow
            | LayerIndicatorKey::Outline => return NodeAction::None,
        }
        NodeAction::Run(
            Task::future(theme_store::save_layer_overrides(
                self.layer,
                self.overrides,
            ))
            .map(move |store_outcome| {
                controlled_setting(
                    Key::from(key),
                    ControlMessage::persisted(value, store_outcome),
                )
            }),
        )
    }
}
