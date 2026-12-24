use corredo::theming::{FrameStyle, OutlineTracing, ShadowCasting};
use sottomano_compositor_model::compositor_styling_model::{EdgeShadowShape, EdgeShadowVisibility};

use crate::{
    layer_appearance::{BackdropBlur, LayerAppearance, ShellLayer},
    shell_appearance::{
        PanelFraming, PanelGroupFraming, PanelsAppearance, ScreenEdgeShadow, ShellAppearance,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ThemeSetting<Value> {
    #[default]
    FromTheme,
    Overridden(Value),
}

impl<Value: Copy> ThemeSetting<Value> {
    #[must_use]
    pub fn resolved(self, theme_value: Value) -> Value {
        match self {
            ThemeSetting::FromTheme => theme_value,
            ThemeSetting::Overridden(value) => value,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LayerOverrides {
    pub opacity: ThemeSetting<f32>,
    pub corner_radius_px: ThemeSetting<f32>,
    pub backdrop_blur: ThemeSetting<BackdropBlur>,
    pub shadow_casting: ThemeSetting<ShadowCasting>,
    pub shadow_softness_px: ThemeSetting<f32>,
    pub shadow_opacity: ThemeSetting<f32>,
    pub outline_tracing: ThemeSetting<OutlineTracing>,
    pub outline_opacity: ThemeSetting<f32>,
}

impl LayerOverrides {
    #[must_use]
    pub fn applied_to(self, theme_look: LayerAppearance) -> LayerAppearance {
        let theme_frame = theme_look.frame;
        LayerAppearance {
            frame: FrameStyle {
                opacity: self.opacity.resolved(theme_frame.opacity),
                corner_radius_px: self.corner_radius_px.resolved(theme_frame.corner_radius_px),
                shadow_casting: self.shadow_casting.resolved(theme_frame.shadow_casting),
                shadow_softness_px: self
                    .shadow_softness_px
                    .resolved(theme_frame.shadow_softness_px),
                shadow_opacity: self.shadow_opacity.resolved(theme_frame.shadow_opacity),
                outline_tracing: self.outline_tracing.resolved(theme_frame.outline_tracing),
                outline_opacity: self.outline_opacity.resolved(theme_frame.outline_opacity),
                ..theme_frame
            },
            backdrop_blur: self.backdrop_blur.resolved(theme_look.backdrop_blur),
        }
    }

    fn changed_settings(
        self,
        layer: ShellLayer,
        theme_look: LayerAppearance,
    ) -> Vec<ChangedSetting> {
        let theme_frame = theme_look.frame;
        let group = layer.title();
        [
            changed_setting(group, "opacity", self.opacity, theme_frame.opacity, percent),
            changed_setting(
                group,
                "corner radius",
                self.corner_radius_px,
                theme_frame.corner_radius_px,
                pixels,
            ),
            changed_setting(
                group,
                "blur background",
                self.backdrop_blur,
                theme_look.backdrop_blur,
                |blur| switched(blur, BackdropBlur::Blurred),
            ),
            changed_setting(
                group,
                "drop shadow",
                self.shadow_casting,
                theme_frame.shadow_casting,
                |casting| switched(casting, ShadowCasting::Cast),
            ),
            changed_setting(
                group,
                "drop shadow softness",
                self.shadow_softness_px,
                theme_frame.shadow_softness_px,
                pixels,
            ),
            changed_setting(
                group,
                "drop shadow opacity",
                self.shadow_opacity,
                theme_frame.shadow_opacity,
                percent,
            ),
            changed_setting(
                group,
                "outline",
                self.outline_tracing,
                theme_frame.outline_tracing,
                |tracing| switched(tracing, OutlineTracing::Drawn),
            ),
            changed_setting(
                group,
                "outline opacity",
                self.outline_opacity,
                theme_frame.outline_opacity,
                percent,
            ),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PanelFramingOverrides {
    pub group_framing: ThemeSetting<PanelGroupFraming>,
    pub float_offset_px: ThemeSetting<f32>,
}

impl PanelFramingOverrides {
    #[must_use]
    pub fn applied_to(self, theme_framing: PanelFraming) -> PanelFraming {
        PanelFraming {
            group_framing: self.group_framing.resolved(theme_framing.group_framing),
            float_offset_px: self.float_offset_px.resolved(theme_framing.float_offset_px),
        }
    }

    fn changed_settings(self, theme_framing: PanelFraming) -> Vec<ChangedSetting> {
        let group = ShellLayer::Panels.title();
        [
            changed_setting(
                group,
                "disconnected groups",
                self.group_framing,
                theme_framing.group_framing,
                |framing| switched(framing, PanelGroupFraming::Disconnected),
            ),
            changed_setting(
                group,
                "float offset",
                self.float_offset_px,
                theme_framing.float_offset_px,
                pixels,
            ),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EdgeShadowOverrides {
    pub visibility: ThemeSetting<EdgeShadowVisibility>,
    pub opacity: ThemeSetting<f32>,
    pub reach_px: ThemeSetting<f32>,
}

impl EdgeShadowOverrides {
    #[must_use]
    pub fn applied_to(self, theme_shadow: ScreenEdgeShadow) -> ScreenEdgeShadow {
        ScreenEdgeShadow {
            visibility: self.visibility.resolved(theme_shadow.visibility),
            shape: EdgeShadowShape {
                opacity: self.opacity.resolved(theme_shadow.shape.opacity),
                reach_px: self.reach_px.resolved(theme_shadow.shape.reach_px),
            },
        }
    }

    fn changed_settings(self, theme_shadow: ScreenEdgeShadow) -> Vec<ChangedSetting> {
        let group = "Screen edge shadow";
        [
            changed_setting(
                group,
                "shown",
                self.visibility,
                theme_shadow.visibility,
                |visibility| switched(visibility, EdgeShadowVisibility::Shown),
            ),
            changed_setting(
                group,
                "opacity",
                self.opacity,
                theme_shadow.shape.opacity,
                percent,
            ),
            changed_setting(
                group,
                "reach",
                self.reach_px,
                theme_shadow.shape.reach_px,
                pixels,
            ),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShellOverrides {
    pub panels: LayerOverrides,
    pub panel_framing: PanelFramingOverrides,
    pub sidebar: LayerOverrides,
    pub notifications: LayerOverrides,
    pub tooltips: LayerOverrides,
    pub menus: LayerOverrides,
    pub screen_edge_shadow: EdgeShadowOverrides,
}

impl ShellOverrides {
    #[must_use]
    pub fn applied_to(self, theme_appearance: ShellAppearance) -> ShellAppearance {
        ShellAppearance {
            panels: PanelsAppearance {
                look: self.panels.applied_to(theme_appearance.panels.look),
                framing: self
                    .panel_framing
                    .applied_to(theme_appearance.panels.framing),
                contrast: theme_appearance.panels.contrast,
            },
            sidebar: self.sidebar.applied_to(theme_appearance.sidebar),
            notifications: self
                .notifications
                .applied_to(theme_appearance.notifications),
            tooltips: self.tooltips.applied_to(theme_appearance.tooltips),
            menus: self.menus.applied_to(theme_appearance.menus),
            screen_edge_shadow: self
                .screen_edge_shadow
                .applied_to(theme_appearance.screen_edge_shadow),
        }
    }

    #[must_use]
    pub fn layer(self, layer: ShellLayer) -> LayerOverrides {
        match layer {
            ShellLayer::Panels => self.panels,
            ShellLayer::Sidebar => self.sidebar,
            ShellLayer::Notifications => self.notifications,
            ShellLayer::Tooltips => self.tooltips,
            ShellLayer::Menus => self.menus,
        }
    }

    #[must_use]
    pub fn changed_settings(self, theme_appearance: ShellAppearance) -> Vec<ChangedSetting> {
        self.panels
            .changed_settings(ShellLayer::Panels, theme_appearance.panels.look)
            .into_iter()
            .chain(
                self.panel_framing
                    .changed_settings(theme_appearance.panels.framing),
            )
            .chain(
                self.sidebar
                    .changed_settings(ShellLayer::Sidebar, theme_appearance.sidebar),
            )
            .chain(
                self.menus
                    .changed_settings(ShellLayer::Menus, theme_appearance.menus),
            )
            .chain(
                self.tooltips
                    .changed_settings(ShellLayer::Tooltips, theme_appearance.tooltips),
            )
            .chain(
                self.notifications
                    .changed_settings(ShellLayer::Notifications, theme_appearance.notifications),
            )
            .chain(
                self.screen_edge_shadow
                    .changed_settings(theme_appearance.screen_edge_shadow),
            )
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedSetting {
    pub setting: String,
    pub yours: String,
    pub theme: String,
}

fn changed_setting<Value: Copy>(
    group: &str,
    property: &str,
    setting: ThemeSetting<Value>,
    theme_value: Value,
    readout: impl Fn(Value) -> String,
) -> Option<ChangedSetting> {
    let ThemeSetting::Overridden(yours) = setting else {
        return None;
    };
    Some(ChangedSetting {
        setting: format!("{group} {property}"),
        yours: readout(yours),
        theme: readout(theme_value),
    })
}

fn percent(fraction: f32) -> String {
    format!("{} %", (fraction * 100.0).round())
}

fn pixels(length_px: f32) -> String {
    format!("{} px", length_px.round())
}

fn switched<Setting: PartialEq + Copy>(setting: Setting, switched_on: Setting) -> String {
    if setting == switched_on {
        "on".to_owned()
    } else {
        "off".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;

    use super::*;
    use crate::{
        shell_appearance::PanelContrast,
        shell_themes::{SHELL_THEMES, ShellTheme},
    };

    #[test]
    fn no_overrides_leave_every_theme_look_unchanged() {
        SHELL_THEMES.into_iter().for_each(|theme| {
            [ColorMode::Dark, ColorMode::Light]
                .into_iter()
                .for_each(|scheme| {
                    let theme_appearance = theme.appearance(scheme);
                    assert_eq!(
                        ShellOverrides::default().applied_to(theme_appearance),
                        theme_appearance
                    );
                    assert!(
                        ShellOverrides::default()
                            .changed_settings(theme_appearance)
                            .is_empty()
                    );
                });
        });
    }

    #[test]
    fn only_the_light_look_of_clear_inverts_the_panels() {
        SHELL_THEMES.into_iter().for_each(|theme| {
            [ColorMode::Dark, ColorMode::Light]
                .into_iter()
                .for_each(|scheme| {
                    let expected_contrast = match (theme, scheme) {
                        (ShellTheme::Clear, ColorMode::Light) => PanelContrast::Inverted,
                        _ => PanelContrast::Regular,
                    };
                    assert_eq!(theme.appearance(scheme).panels.contrast, expected_contrast);
                });
        });
    }

    #[test]
    fn an_override_applies_under_both_schemes_and_the_rest_follows_the_theme() {
        let overrides = ShellOverrides {
            sidebar: LayerOverrides {
                opacity: ThemeSetting::Overridden(0.25),
                ..LayerOverrides::default()
            },
            ..ShellOverrides::default()
        };
        [ColorMode::Dark, ColorMode::Light]
            .into_iter()
            .for_each(|scheme| {
                let theme_appearance = ShellTheme::Frosted.appearance(scheme);
                let resolved = overrides.applied_to(theme_appearance);
                assert_eq!(resolved.sidebar, theme_appearance.sidebar.opacity(0.25));
                assert_eq!(resolved.panels, theme_appearance.panels);
                assert_eq!(overrides.changed_settings(theme_appearance).len(), 1);
            });
    }
}
