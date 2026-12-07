mod layer_appearance_update;
mod layer_appearance_views;
mod sqlite_layer_styles;

use corredo::theming::{FrameStyle, OutlineTracing, ShadowCasting};
use iced::Task;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    desktop_panels::region_reporter::BackdropBlur,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::NodeName,
    shell_theme::shell_layer_appearance::{LayerAppearance, ShellLayer},
};
use sottomano_toml_config::Config;

use crate::{
    bottom_start_zone::settings_menu::{
        setting_slider_row::{SettingSliderRow, SliderRowMessage},
        setting_switch_row::{SettingSwitchRow, SwitchRowMessage},
    },
    group_indicators::{
        node_tree::{GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelNode},
        slider_control::{ControlMessage, SliderControl},
        toggle_control::{SwitchPosition, SwitchPresses},
    },
};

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
    Loaded(LayerAppearance),
    Adopted(LayerAppearance),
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
    pub opacity: SettingSliderRow,
    pub corner_radius: SettingSliderRow,
    pub shadow_softness: SettingSliderRow,
    pub shadow_opacity: SettingSliderRow,
    pub outline_opacity: SettingSliderRow,
    pub blur: SettingSwitchRow<BackdropBlur>,
    pub shadow: SettingSwitchRow<ShadowCasting>,
    pub outline: SettingSwitchRow<OutlineTracing>,
    pub backdrop_blur: BackdropBlur,
    pub shadow_casting: ShadowCasting,
    pub outline_tracing: OutlineTracing,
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
        let defaults = layer.default_appearance();
        let slider_row = |slider: SliderControl| SettingSliderRow {
            state: IndicatorState::from(group.row_key(NodeName::Named(slider.name.clone()))),
            slider,
        };
        let row_state = |name| IndicatorState::from(group.row_key(NodeName::fixed(name)));
        let mut appearance_controls = Self {
            layer,
            backdrop_blur: defaults.backdrop_blur,
            shadow_casting: defaults.frame.shadow_casting,
            outline_tracing: defaults.frame.outline_tracing,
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
        appearance_controls.adopt_loaded(defaults);
        appearance_controls
    }

    pub fn load(layer: ShellLayer) -> Task<AppearanceMessage> {
        Task::perform(sqlite_layer_styles::load(layer), AppearanceMessage::Loaded)
    }

    #[must_use]
    pub fn appearance(&self) -> LayerAppearance {
        let reported =
            |row: &SettingSliderRow| row.slider.expanding_slider.synced_value.reported_value();
        LayerAppearance {
            frame: FrameStyle {
                opacity: reported(&self.opacity) / 100.0,
                corner_radius_px: reported(&self.corner_radius),
                shadow_casting: self.shadow_casting,
                shadow_softness_px: reported(&self.shadow_softness),
                shadow_opacity: reported(&self.shadow_opacity) / 100.0,
                outline_tracing: self.outline_tracing,
                outline_opacity: reported(&self.outline_opacity) / 100.0,
                ..self.layer.default_appearance().frame
            },
            backdrop_blur: self.backdrop_blur,
        }
    }

    fn adopt_loaded(&mut self, appearance: LayerAppearance) {
        self.backdrop_blur = appearance.backdrop_blur;
        self.shadow_casting = appearance.frame.shadow_casting;
        self.outline_tracing = appearance.frame.outline_tracing;
        self.opacity
            .slider
            .update(ControlMessage::Sample(appearance.frame.opacity * 100.0));
        self.corner_radius
            .slider
            .update(ControlMessage::Sample(appearance.frame.corner_radius_px));
        self.shadow_softness
            .slider
            .update(ControlMessage::Sample(appearance.frame.shadow_softness_px));
        self.shadow_opacity.slider.update(ControlMessage::Sample(
            appearance.frame.shadow_opacity * 100.0,
        ));
        self.outline_opacity.slider.update(ControlMessage::Sample(
            appearance.frame.outline_opacity * 100.0,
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
