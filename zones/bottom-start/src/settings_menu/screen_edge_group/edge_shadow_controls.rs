use sottomano_compositor_model::compositor_styling_model::{EdgeShadowShape, EdgeShadowVisibility};
use sottomano_panel_nodes::group_indicators::slider_control::{ControlMessage, SliderControl};
use sottomano_shell_themes::{
    shell_appearance::ScreenEdgeShadow, shell_themes::ShellTheme,
    theme_overrides::EdgeShadowOverrides,
};
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_keys::screen_edge_indicators::ScreenEdgeIndicatorKey,
};

use super::PERCENT_PER_UNIT;

pub struct EdgeShadowControls {
    pub theme: ShellTheme,
    pub theme_shadow: ScreenEdgeShadow,
    pub overrides: EdgeShadowOverrides,
    pub opacity: SliderControl,
    pub reach_px: SliderControl,
}

impl Default for EdgeShadowControls {
    fn default() -> Self {
        let opacity_percent_range = EdgeShadowShape::OPACITY_RANGE.start() * PERCENT_PER_UNIT
            ..=EdgeShadowShape::OPACITY_RANGE.end() * PERCENT_PER_UNIT;
        let mut shadow_controls = Self {
            theme: ShellTheme::default(),
            theme_shadow: ScreenEdgeShadow::default(),
            overrides: EdgeShadowOverrides::default(),
            opacity: SliderControl::new(
                ScreenEdgeIndicatorKey::EdgeShadowOpacity.title(),
                opacity_percent_range,
                Phosphor::CircleHalf(Weight::Regular),
            )
            .icon_only()
            .readout(|value, _| format!("{} %", value.round())),
            reach_px: SliderControl::new(
                ScreenEdgeIndicatorKey::EdgeShadowReach.title(),
                EdgeShadowShape::REACH_RANGE_PX,
                Phosphor::ArrowsOutLineVertical(Weight::Regular),
            )
            .icon_only()
            .readout(|value, _| format!("{} px", value.round())),
        };
        shadow_controls.resample_sliders();
        shadow_controls
    }
}

impl EdgeShadowControls {
    #[must_use]
    pub fn shape(&self) -> EdgeShadowShape {
        EdgeShadowShape {
            opacity: self.opacity.expanding_slider.synced_value.shown_value() / PERCENT_PER_UNIT,
            reach_px: self.reach_px.expanding_slider.synced_value.shown_value(),
        }
    }

    #[must_use]
    pub fn visibility(&self) -> EdgeShadowVisibility {
        self.overrides
            .visibility
            .resolved(self.theme_shadow.visibility)
    }

    pub(super) fn resample_sliders(&mut self) {
        let resolved = self.overrides.applied_to(self.theme_shadow);
        self.opacity.update(ControlMessage::SourceReported(
            resolved.shape.opacity * PERCENT_PER_UNIT,
        ));
        self.reach_px
            .update(ControlMessage::SourceReported(resolved.shape.reach_px));
    }
}
