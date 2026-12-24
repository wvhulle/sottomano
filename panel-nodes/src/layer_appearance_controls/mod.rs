mod layer_appearance_update;
mod layer_appearance_views;

use corredo::theming::{FrameStyle, OutlineTracing, ShadowCasting};
use sottomano_shell_themes::{
    layer_appearance::{BackdropBlur, LayerAppearance, ShellLayer},
    shell_themes::ShellTheme,
    theme_overrides::LayerOverrides,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        node_tree::{GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelNode},
        slider_control::{ControlMessage, SliderControl},
        toggle_control::{SwitchPosition, SwitchPresses},
    },
    setting_rows::{
        SettingOrigin,
        setting_slider_row::{SettingSliderRow, SliderRowMessage},
        setting_switch_row::{SettingSwitchRow, SwitchRowFromParent, SwitchRowMessage},
    },
};

const PERCENT_PER_UNIT: f32 = 100.0;

const BLUR_NAME: &str = "Blur background";
const SHADOW_NAME: &str = "Drop shadow";
const OUTLINE_NAME: &str = "Outline";

#[derive(Debug, Clone)]
pub enum AppearanceMessage {
    Opacity(SliderRowMessage),
    CornerRadius(SliderRowMessage),
    ShadowSoftness(SliderRowMessage),
    ShadowOpacity(SliderRowMessage),
    OutlineOpacity(SliderRowMessage),
    Blur(SwitchRowMessage),
    Shadow(SwitchRowMessage),
    Outline(SwitchRowMessage),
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
    pub opacity: SettingSliderRow,
    pub corner_radius: SettingSliderRow,
    pub shadow_softness: SettingSliderRow,
    pub shadow_opacity: SettingSliderRow,
    pub outline_opacity: SettingSliderRow,
    pub blur: SettingSwitchRow<BackdropBlur>,
    pub shadow: SettingSwitchRow<ShadowCasting>,
    pub outline: SettingSwitchRow<OutlineTracing>,
}

pub(super) struct LayerRowInputs {
    pub opacity: SettingOrigin<f32>,
    pub corner_radius: SettingOrigin<f32>,
    pub shadow_softness: SettingOrigin<f32>,
    pub shadow_opacity: SettingOrigin<f32>,
    pub outline_opacity: SettingOrigin<f32>,
    pub blur: SwitchRowFromParent<BackdropBlur>,
    pub shadow: SwitchRowFromParent<ShadowCasting>,
    pub outline: SwitchRowFromParent<OutlineTracing>,
}

fn percent_readout(value: f32, _locale: chrono::Locale) -> String {
    format!("{} %", value.round())
}

fn pixel_readout(value: f32, _locale: chrono::Locale) -> String {
    format!("{} px", value.round())
}

impl LayerAppearanceControls {
    #[must_use]
    pub fn new(layer: ShellLayer, group: &GroupState) -> Self {
        let theme = ShellTheme::default();
        let slider_row = |slider: SliderControl| SettingSliderRow {
            state: IndicatorState::from(group.row_key(&NodeName::Named(slider.name.clone()))),
            slider,
        };
        let row_state = |name| IndicatorState::from(group.row_key(&NodeName::fixed(name)));
        let mut appearance_controls = Self {
            layer,
            theme,
            theme_look: theme.appearance(ColorMode::Dark).layer(layer),
            overrides: LayerOverrides::default(),
            opacity: slider_row(
                SliderControl::new(
                    "Opacity",
                    0.0..=100.0,
                    Phosphor::SquareHalf(Weight::Regular),
                )
                .readout(percent_readout)
                .icon_only(),
            ),
            corner_radius: slider_row(
                SliderControl::new(
                    "Corner radius",
                    0.0..=16.0,
                    Phosphor::FrameCorners(Weight::Regular),
                )
                .readout(pixel_readout)
                .icon_only(),
            ),
            shadow_softness: slider_row(
                SliderControl::new(
                    "Drop shadow softness",
                    0.0..=60.0,
                    Phosphor::Feather(Weight::Regular),
                )
                .readout(pixel_readout)
                .icon_only(),
            ),
            shadow_opacity: slider_row(
                SliderControl::new(
                    "Drop shadow opacity",
                    0.0..=100.0,
                    Phosphor::CircleHalf(Weight::Regular),
                )
                .readout(percent_readout)
                .icon_only(),
            ),
            outline_opacity: slider_row(
                SliderControl::new(
                    "Outline opacity",
                    0.0..=100.0,
                    Phosphor::SquareHalfBottom(Weight::Regular),
                )
                .readout(percent_readout)
                .icon_only(),
            ),
            blur: SettingSwitchRow {
                name: BLUR_NAME,
                glyph: |_| Phosphor::Snowflake(Weight::Regular),
                presses: SwitchPresses {
                    turning_on: "frost the background behind this layer",
                    turning_off: "stop blurring behind this layer",
                },
                state: row_state(BLUR_NAME),
            },
            shadow: SettingSwitchRow {
                name: SHADOW_NAME,
                glyph: |_| Phosphor::SelectionBackground(Weight::Regular),
                presses: SwitchPresses {
                    turning_on: "cast a drop shadow under this layer",
                    turning_off: "remove the drop shadow",
                },
                state: row_state(SHADOW_NAME),
            },
            outline: SettingSwitchRow {
                name: OUTLINE_NAME,
                glyph: |_| Phosphor::Rectangle(Weight::Regular),
                presses: SwitchPresses {
                    turning_on: "trace the edges facing the screen interior",
                    turning_off: "remove the edge outline",
                },
                state: row_state(OUTLINE_NAME),
            },
        };
        appearance_controls.resample_sliders();
        appearance_controls
    }

    #[must_use]
    pub fn resolved_look(&self) -> LayerAppearance {
        self.overrides.applied_to(self.theme_look)
    }

    pub(super) fn row_inputs(&self) -> LayerRowInputs {
        let theme = self.theme;
        let theme_frame = self.theme_look.frame;
        let resolved = self.resolved_look();
        LayerRowInputs {
            opacity: SettingOrigin::themed(
                theme,
                self.overrides.opacity,
                theme_frame.opacity * PERCENT_PER_UNIT,
            ),
            corner_radius: SettingOrigin::themed(
                theme,
                self.overrides.corner_radius_px,
                theme_frame.corner_radius_px,
            ),
            shadow_softness: SettingOrigin::themed(
                theme,
                self.overrides.shadow_softness_px,
                theme_frame.shadow_softness_px,
            ),
            shadow_opacity: SettingOrigin::themed(
                theme,
                self.overrides.shadow_opacity,
                theme_frame.shadow_opacity * PERCENT_PER_UNIT,
            ),
            outline_opacity: SettingOrigin::themed(
                theme,
                self.overrides.outline_opacity,
                theme_frame.outline_opacity * PERCENT_PER_UNIT,
            ),
            blur: SwitchRowFromParent {
                setting: resolved.backdrop_blur,
                origin: SettingOrigin::themed(
                    theme,
                    self.overrides.backdrop_blur,
                    self.theme_look.backdrop_blur,
                ),
            },
            shadow: SwitchRowFromParent {
                setting: resolved.frame.shadow_casting,
                origin: SettingOrigin::themed(
                    theme,
                    self.overrides.shadow_casting,
                    theme_frame.shadow_casting,
                ),
            },
            outline: SwitchRowFromParent {
                setting: resolved.frame.outline_tracing,
                origin: SettingOrigin::themed(
                    theme,
                    self.overrides.outline_tracing,
                    theme_frame.outline_tracing,
                ),
            },
        }
    }

    #[must_use]
    pub fn appearance(&self) -> LayerAppearance {
        let reported =
            |row: &SettingSliderRow| row.slider.expanding_slider.synced_value.reported_value();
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

    pub(super) fn resample_sliders(&mut self) {
        let appearance = self.resolved_look();
        self.opacity.slider.update(ControlMessage::Sample(
            appearance.frame.opacity * PERCENT_PER_UNIT,
        ));
        self.corner_radius
            .slider
            .update(ControlMessage::Sample(appearance.frame.corner_radius_px));
        self.shadow_softness
            .slider
            .update(ControlMessage::Sample(appearance.frame.shadow_softness_px));
        self.shadow_opacity.slider.update(ControlMessage::Sample(
            appearance.frame.shadow_opacity * PERCENT_PER_UNIT,
        ));
        self.outline_opacity.slider.update(ControlMessage::Sample(
            appearance.frame.outline_opacity * PERCENT_PER_UNIT,
        ));
    }

    pub fn close(&mut self) {
        self.opacity.slider.close();
        self.corner_radius.slider.close();
        self.shadow_softness.slider.close();
        self.shadow_opacity.slider.close();
        self.outline_opacity.slider.close();
    }

    pub fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
        group_state: &GroupState,
    ) -> NodeAction<AppearanceMessage> {
        NodeAction::Batch(vec![
            self.opacity
                .update(
                    SliderRowMessage::State(message.clone()),
                    config,
                    clock,
                    group_state,
                )
                .map(AppearanceMessage::Opacity),
            self.corner_radius
                .update(
                    SliderRowMessage::State(message.clone()),
                    config,
                    clock,
                    group_state,
                )
                .map(AppearanceMessage::CornerRadius),
            self.shadow_softness
                .update(
                    SliderRowMessage::State(message.clone()),
                    config,
                    clock,
                    group_state,
                )
                .map(AppearanceMessage::ShadowSoftness),
            self.shadow_opacity
                .update(
                    SliderRowMessage::State(message.clone()),
                    config,
                    clock,
                    group_state,
                )
                .map(AppearanceMessage::ShadowOpacity),
            self.outline_opacity
                .update(
                    SliderRowMessage::State(message.clone()),
                    config,
                    clock,
                    group_state,
                )
                .map(AppearanceMessage::OutlineOpacity),
            self.blur
                .update(
                    SwitchRowMessage::State(message.clone()),
                    config,
                    clock,
                    group_state,
                )
                .map(AppearanceMessage::Blur),
            self.shadow
                .update(
                    SwitchRowMessage::State(message.clone()),
                    config,
                    clock,
                    group_state,
                )
                .map(AppearanceMessage::Shadow),
            self.outline
                .update(
                    SwitchRowMessage::State(message.clone()),
                    config,
                    clock,
                    group_state,
                )
                .map(AppearanceMessage::Outline),
        ])
    }
}
