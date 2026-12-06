use crate::group_indicators::{
    panel_node::{ErasedIndicator, ErasedNode},
    slider_control::{SliderControl, slider_control_indicator::SliderIndicator},
    toggle_control::ToggleIndicator,
};
mod sqlite_layer_styles;

use corredo::theming::{FrameStyle, OutlineTracing, ShadowCasting};
use iced::Task;
use sottomano_surfaces::{
    background_runtime::background_work::logged_failure_task,
    desktop_panels::region_reporter::BackdropBlur,
    glyph_icons::phosphor::{Phosphor, Weight},
    shell_theme::shell_layer_appearance::{LayerAppearance, ShellLayer},
};

use self::sqlite_layer_styles::LayerStyleChange;
use crate::group_indicators::{
    indicator_group_interaction::IndicatorGroupInteraction,
    slider_control::{Action as SliderAction, ControlMessage},
    toggle_control::{IconToggle, SwitchPosition, SwitchPresses},
};

#[derive(Debug, Clone)]
pub enum AppearanceMessage {
    Opacity(ControlMessage),
    CornerRadius(ControlMessage),
    ShadowSoftness(ControlMessage),
    ShadowOpacity(ControlMessage),
    OutlineOpacity(ControlMessage),
    ToggleBlur,
    ToggleShadow,
    ToggleOutline,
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

fn blur_toggle(backdrop_blur: BackdropBlur) -> IconToggle {
    IconToggle::new(
        "Blur background",
        Phosphor::Snowflake(Weight::Regular),
        backdrop_blur,
        SwitchPresses {
            turning_on: "frost the background behind this layer",
            turning_off: "stop blurring behind this layer",
        },
    )
}

fn shadow_toggle(shadow_casting: ShadowCasting) -> IconToggle {
    IconToggle::new(
        "Drop shadow",
        Phosphor::SelectionBackground(Weight::Regular),
        shadow_casting,
        SwitchPresses {
            turning_on: "cast a drop shadow under this layer",
            turning_off: "remove the drop shadow",
        },
    )
}

fn outline_toggle(outline_tracing: OutlineTracing) -> IconToggle {
    IconToggle::new(
        "Outline",
        Phosphor::Rectangle(Weight::Regular),
        outline_tracing,
        SwitchPresses {
            turning_on: "trace the edges facing the screen interior",
            turning_off: "remove the edge outline",
        },
    )
}

pub struct LayerAppearanceControls {
    layer: ShellLayer,
    opacity: SliderControl,
    corner_radius: SliderControl,
    shadow_softness: SliderControl,
    shadow_opacity: SliderControl,
    outline_opacity: SliderControl,
    backdrop_blur: BackdropBlur,
    shadow_casting: ShadowCasting,
    outline_tracing: OutlineTracing,
}

impl LayerAppearanceControls {
    #[must_use]
    pub fn new(layer: ShellLayer) -> Self {
        let defaults = layer.default_appearance();
        let mut appearance_controls = Self {
            layer,
            backdrop_blur: defaults.backdrop_blur,
            shadow_casting: defaults.frame.shadow_casting,
            outline_tracing: defaults.frame.outline_tracing,
            opacity: SliderControl::new(
                "Opacity",
                0.0..=100.0,
                Phosphor::SquareHalf(Weight::Regular),
            )
            .readout(|value, _| format!("{} %", value.round()))
            .icon_only(),
            corner_radius: SliderControl::new(
                "Corner radius",
                0.0..=16.0,
                Phosphor::FrameCorners(Weight::Regular),
            )
            .readout(|value, _| format!("{} px", value.round()))
            .icon_only(),
            shadow_softness: SliderControl::new(
                "Drop shadow softness",
                0.0..=60.0,
                Phosphor::Feather(Weight::Regular),
            )
            .readout(|value, _| format!("{} px", value.round()))
            .icon_only(),
            shadow_opacity: SliderControl::new(
                "Drop shadow opacity",
                0.0..=100.0,
                Phosphor::CircleHalf(Weight::Regular),
            )
            .readout(|value, _| format!("{} %", value.round()))
            .icon_only(),
            outline_opacity: SliderControl::new(
                "Outline opacity",
                0.0..=100.0,
                Phosphor::SquareHalfBottom(Weight::Regular),
            )
            .readout(|value, _| format!("{} %", value.round()))
            .icon_only(),
        };
        appearance_controls.adopt_loaded(defaults);
        appearance_controls
    }

    pub fn load(layer: ShellLayer) -> Task<AppearanceMessage> {
        Task::perform(sqlite_layer_styles::load(layer), AppearanceMessage::Loaded)
    }

    #[must_use]
    pub fn appearance(&self) -> LayerAppearance {
        LayerAppearance {
            frame: FrameStyle {
                opacity: self.opacity.expanding_slider.synced_value.reported_value() / 100.0,
                corner_radius_px: self
                    .corner_radius
                    .expanding_slider
                    .synced_value
                    .reported_value(),
                shadow_casting: self.shadow_casting,
                shadow_softness_px: self
                    .shadow_softness
                    .expanding_slider
                    .synced_value
                    .reported_value(),
                shadow_opacity: self
                    .shadow_opacity
                    .expanding_slider
                    .synced_value
                    .reported_value()
                    / 100.0,
                outline_tracing: self.outline_tracing,
                outline_opacity: self
                    .outline_opacity
                    .expanding_slider
                    .synced_value
                    .reported_value()
                    / 100.0,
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
            .update(ControlMessage::Sample(appearance.frame.opacity * 100.0));
        self.corner_radius
            .update(ControlMessage::Sample(appearance.frame.corner_radius_px));
        self.shadow_softness
            .update(ControlMessage::Sample(appearance.frame.shadow_softness_px));
        self.shadow_opacity.update(ControlMessage::Sample(
            appearance.frame.shadow_opacity * 100.0,
        ));
        self.outline_opacity.update(ControlMessage::Sample(
            appearance.frame.outline_opacity * 100.0,
        ));
    }

    pub fn close(&mut self) {
        self.opacity.close();
        self.corner_radius.close();
        self.shadow_softness.close();
        self.shadow_opacity.close();
        self.outline_opacity.close();
    }

    pub fn update(&mut self, msg: AppearanceMessage) -> Task<AppearanceMessage> {
        match msg {
            AppearanceMessage::Opacity(control) => {
                let SliderAction::Commit(value) = self.opacity.update(control) else {
                    return Task::none();
                };
                self.persist_slider(
                    LayerStyleChange::Opacity(value / 100.0),
                    value,
                    AppearanceMessage::Opacity,
                )
            }
            AppearanceMessage::CornerRadius(control) => {
                let SliderAction::Commit(value) = self.corner_radius.update(control) else {
                    return Task::none();
                };
                self.persist_slider(
                    LayerStyleChange::CornerRadius(value),
                    value,
                    AppearanceMessage::CornerRadius,
                )
            }
            AppearanceMessage::ShadowSoftness(control) => {
                let SliderAction::Commit(value) = self.shadow_softness.update(control) else {
                    return Task::none();
                };
                self.persist_slider(
                    LayerStyleChange::ShadowSoftness(value),
                    value,
                    AppearanceMessage::ShadowSoftness,
                )
            }
            AppearanceMessage::ShadowOpacity(control) => {
                let SliderAction::Commit(value) = self.shadow_opacity.update(control) else {
                    return Task::none();
                };
                self.persist_slider(
                    LayerStyleChange::ShadowOpacity(value / 100.0),
                    value,
                    AppearanceMessage::ShadowOpacity,
                )
            }
            AppearanceMessage::OutlineOpacity(control) => {
                let SliderAction::Commit(value) = self.outline_opacity.update(control) else {
                    return Task::none();
                };
                self.persist_slider(
                    LayerStyleChange::OutlineOpacity(value / 100.0),
                    value,
                    AppearanceMessage::OutlineOpacity,
                )
            }
            AppearanceMessage::ToggleBlur => {
                self.backdrop_blur = self.backdrop_blur.toggled();
                self.persist_switch(LayerStyleChange::Blur(self.backdrop_blur))
            }
            AppearanceMessage::ToggleShadow => {
                self.shadow_casting = self.shadow_casting.toggled();
                self.persist_switch(LayerStyleChange::Shadow(self.shadow_casting))
            }
            AppearanceMessage::ToggleOutline => {
                self.outline_tracing = self.outline_tracing.toggled();
                self.persist_switch(LayerStyleChange::Outline(self.outline_tracing))
            }
            AppearanceMessage::Loaded(appearance) => {
                self.adopt_loaded(appearance);
                Task::none()
            }
            AppearanceMessage::Adopted(appearance) => {
                self.adopt_loaded(appearance);
                logged_failure_task(
                    "layer appearance: save".to_owned(),
                    sqlite_layer_styles::save_appearance(self.layer, appearance),
                )
            }
        }
    }

    fn persist_slider(
        &self,
        change: LayerStyleChange,
        value: f32,
        on_control: fn(ControlMessage) -> AppearanceMessage,
    ) -> Task<AppearanceMessage> {
        Task::future(sqlite_layer_styles::save(self.layer, change))
            .map(move |store_outcome| on_control(ControlMessage::persisted(value, store_outcome)))
    }

    fn persist_switch(&self, change: LayerStyleChange) -> Task<AppearanceMessage> {
        logged_failure_task(
            "layer appearance: save".to_owned(),
            sqlite_layer_styles::save(self.layer, change),
        )
    }

    pub fn nodes<'view, M: Into<IndicatorGroupInteraction> + Clone + 'view>(
        &'view self,
        lift: fn(AppearanceMessage) -> M,
    ) -> [ErasedNode<'view>; 8] {
        [
            ErasedIndicator(SliderIndicator {
                slider: &self.opacity,
                on_control: move |control| lift(AppearanceMessage::Opacity(control)),
                describe: SliderControl::readout_hover_card,
            })
            .into(),
            ErasedIndicator(SliderIndicator {
                slider: &self.corner_radius,
                on_control: move |control| lift(AppearanceMessage::CornerRadius(control)),
                describe: SliderControl::readout_hover_card,
            })
            .into(),
            ErasedIndicator(ToggleIndicator {
                toggle: blur_toggle(self.backdrop_blur),
                interaction: lift(AppearanceMessage::ToggleBlur),
                card: Vec::new(),
            })
            .into(),
            ErasedIndicator(ToggleIndicator {
                toggle: shadow_toggle(self.shadow_casting),
                interaction: lift(AppearanceMessage::ToggleShadow),
                card: Vec::new(),
            })
            .into(),
            ErasedIndicator(SliderIndicator {
                slider: &self.shadow_softness,
                on_control: move |control| lift(AppearanceMessage::ShadowSoftness(control)),
                describe: SliderControl::readout_hover_card,
            })
            .into(),
            ErasedIndicator(SliderIndicator {
                slider: &self.shadow_opacity,
                on_control: move |control| lift(AppearanceMessage::ShadowOpacity(control)),
                describe: SliderControl::readout_hover_card,
            })
            .into(),
            ErasedIndicator(ToggleIndicator {
                toggle: outline_toggle(self.outline_tracing),
                interaction: lift(AppearanceMessage::ToggleOutline),
                card: Vec::new(),
            })
            .into(),
            ErasedIndicator(SliderIndicator {
                slider: &self.outline_opacity,
                on_control: move |control| lift(AppearanceMessage::OutlineOpacity(control)),
                describe: SliderControl::readout_hover_card,
            })
            .into(),
        ]
    }
}
