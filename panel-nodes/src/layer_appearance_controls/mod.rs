mod layer_appearance_update;
pub mod layer_indicators;

use corredo::theming::{FrameStyle, OutlineTracing, ShadowCasting};
use sottomano_shell_themes::{
    layer_appearance::{BackdropBlur, LayerAppearance, ShellLayer},
    shell_themes::ShellTheme,
    theme_overrides::LayerOverrides,
};
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_keys::layer_appearance_indicators::LayerIndicatorKey,
};
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;

use crate::group_indicators::{
    slider_control::{ControlMessage, SliderControl},
    toggle_control::SwitchPosition,
};

const PERCENT_PER_UNIT: f32 = 100.0;

#[derive(Debug, Clone, Copy)]
pub enum AppearanceMessage {
    ThemeLookChanged {
        theme: ShellTheme,
        theme_look: LayerAppearance,
    },
    OverridesAdopted(LayerOverrides),
}

impl From<BackdropBlur> for SwitchPosition {
    fn from(backdrop_blur: BackdropBlur) -> Self {
        match backdrop_blur {
            BackdropBlur::Blurred => SwitchPosition::On,
            BackdropBlur::Clear => SwitchPosition::Off,
        }
    }
}

impl From<ShadowCasting> for SwitchPosition {
    fn from(shadow_casting: ShadowCasting) -> Self {
        match shadow_casting {
            ShadowCasting::Cast => SwitchPosition::On,
            ShadowCasting::Omitted => SwitchPosition::Off,
        }
    }
}

impl From<OutlineTracing> for SwitchPosition {
    fn from(outline_tracing: OutlineTracing) -> Self {
        match outline_tracing {
            OutlineTracing::Drawn => SwitchPosition::On,
            OutlineTracing::Omitted => SwitchPosition::Off,
        }
    }
}

pub struct LayerAppearanceControls {
    pub layer: ShellLayer,
    pub theme: ShellTheme,
    pub theme_look: LayerAppearance,
    pub overrides: LayerOverrides,
    pub opacity: SliderControl,
    pub corner_radius: SliderControl,
    pub shadow_softness: SliderControl,
    pub shadow_opacity: SliderControl,
    pub outline_opacity: SliderControl,
}

fn percent_readout(value: f32, _locale: chrono::Locale) -> String {
    format!("{} %", value.round())
}

fn pixel_readout(value: f32, _locale: chrono::Locale) -> String {
    format!("{} px", value.round())
}

impl From<ShellLayer> for LayerAppearanceControls {
    fn from(layer: ShellLayer) -> Self {
        let theme = ShellTheme::default();
        let mut appearance_controls = Self {
            layer,
            theme,
            theme_look: theme.appearance(ColorMode::Dark).layer(layer),
            overrides: LayerOverrides::default(),
            opacity: SliderControl::new(
                LayerIndicatorKey::Opacity.title(),
                0.0..=100.0,
                Phosphor::SquareHalf(Weight::Regular),
            )
            .readout(percent_readout)
            .icon_only(),
            corner_radius: SliderControl::new(
                LayerIndicatorKey::CornerRadius.title(),
                0.0..=16.0,
                Phosphor::FrameCorners(Weight::Regular),
            )
            .readout(pixel_readout)
            .icon_only(),
            shadow_softness: SliderControl::new(
                LayerIndicatorKey::ShadowSoftness.title(),
                0.0..=60.0,
                Phosphor::Feather(Weight::Regular),
            )
            .readout(pixel_readout)
            .icon_only(),
            shadow_opacity: SliderControl::new(
                LayerIndicatorKey::ShadowOpacity.title(),
                0.0..=100.0,
                Phosphor::CircleHalf(Weight::Regular),
            )
            .readout(percent_readout)
            .icon_only(),
            outline_opacity: SliderControl::new(
                LayerIndicatorKey::OutlineOpacity.title(),
                0.0..=100.0,
                Phosphor::SquareHalfBottom(Weight::Regular),
            )
            .readout(percent_readout)
            .icon_only(),
        };
        appearance_controls.resample_sliders();
        appearance_controls
    }
}

impl LayerAppearanceControls {
    #[must_use]
    pub fn resolved_look(&self) -> LayerAppearance {
        self.overrides.applied_to(self.theme_look)
    }

    #[must_use]
    pub fn appearance(&self) -> LayerAppearance {
        let reported = |slider: &SliderControl| slider.expanding_slider.synced_value.reported_value;
        let resolved = self.resolved_look();
        LayerAppearance {
            frame: FrameStyle {
                opacity: reported(&self.opacity) / PERCENT_PER_UNIT,
                corner_radius_px: reported(&self.corner_radius),
                shadow_softness_px: reported(&self.shadow_softness),
                shadow_opacity: reported(&self.shadow_opacity) / PERCENT_PER_UNIT,
                outline_opacity: reported(&self.outline_opacity) / PERCENT_PER_UNIT,
                ..resolved.frame
            },
            backdrop_blur: resolved.backdrop_blur,
        }
    }

    fn resample_sliders(&mut self) {
        let appearance = self.resolved_look();
        self.opacity.update(ControlMessage::SourceReported(
            appearance.frame.opacity * PERCENT_PER_UNIT,
        ));
        self.corner_radius.update(ControlMessage::SourceReported(
            appearance.frame.corner_radius_px,
        ));
        self.shadow_softness.update(ControlMessage::SourceReported(
            appearance.frame.shadow_softness_px,
        ));
        self.shadow_opacity.update(ControlMessage::SourceReported(
            appearance.frame.shadow_opacity * PERCENT_PER_UNIT,
        ));
        self.outline_opacity.update(ControlMessage::SourceReported(
            appearance.frame.outline_opacity * PERCENT_PER_UNIT,
        ));
    }

    pub fn close(&mut self) {
        self.opacity.close();
        self.corner_radius.close();
        self.shadow_softness.close();
        self.shadow_opacity.close();
        self.outline_opacity.close();
    }
}
